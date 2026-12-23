//! In-memory ZIP reading for .mxl files: the central directory as CPython's
//! `zipfile` reads it (end record found through a trailing comment, ZIP64 records, data
//! prepended to the archive, names in cp437 unless flag bit 11 says UTF-8), stored and deflate
//! members (miniz_oxide), local header and CRC-32 checked. Malformed archives: `bad_file`.
//!
//! Offsets are i128: `zipfile`'s are unbounded and may go negative with a bogus prepended-data
//! offset (`concat`). Where `zipfile` raises something other than `BadZipFile` (an extract
//! version above 6.3, a name that is not UTF-8 despite flag bit 11, an encrypted member, a
//! truncated member, corrupt deflate data, a negative offset) the file is the cause: `bad_file`
//! too.

use miniz_oxide::inflate::core::{decompress, inflate_flags, DecompressorOxide};
use miniz_oxide::inflate::TINFLStatus;

use crate::failure::{FailureCode, ImportFailure};

const END_SIG: &[u8; 4] = b"PK\x05\x06";
const END64_LOCATOR_SIG: &[u8; 4] = b"PK\x06\x07";
const END64_SIG: &[u8; 4] = b"PK\x06\x06";
const CENTRAL_SIG: &[u8; 4] = b"PK\x01\x02";
const LOCAL_SIG: &[u8; 4] = b"PK\x03\x04";
const SIZE_END: usize = 22;
const SIZE_END64_LOCATOR: i128 = 20;
const SIZE_END64: i128 = 56;
const SIZE_CENTRAL: usize = 46;
const SIZE_LOCAL: usize = 30;
const MAX_COMMENT: usize = (1 << 16) - 1;
const MAX_EXTRACT_VERSION: u8 = 63;
const FLAG_ENCRYPTED: u16 = 1 << 0;
const FLAG_COMPRESSED_PATCH: u16 = 1 << 5;
const FLAG_STRONG_ENCRYPTION: u16 = 1 << 6;
const FLAG_UTF8: u16 = 1 << 11;
const STORED: u16 = 0;
const DEFLATED: u16 = 8;

/// One central-directory entry (`zipfile.ZipInfo`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    /// `ZipInfo.filename`: cut at the first NUL, or the Unicode Path extra field's name.
    pub name: String,
    /// `ZipInfo.orig_filename`, which the local header must repeat.
    pub orig_name: String,
    /// `ZipInfo.is_dir()`: the name ends with `/`.
    pub is_dir: bool,
    pub flags: u16,
    pub method: u16,
    pub crc: u32,
    pub compressed_size: u64,
    /// Declared uncompressed size.
    pub file_size: u64,
    /// Local header position, prepended data included.
    pub header_offset: i128,
    /// `ZipInfo._end_offset`: the next member's header (or the central directory).
    end_offset: i128,
}

#[derive(Debug)]
pub struct Archive<'a> {
    data: &'a [u8],
    pub members: Vec<Member>,
}

fn bad() -> ImportFailure {
    ImportFailure::new(FailureCode::BadFile, "not a valid .mxl archive")
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

fn u64_at(b: &[u8], i: usize) -> u64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[i..i + 8]);
    u64::from_le_bytes(a)
}

/// `data[start:start + n]` of a BytesIO read: clamped to the data, empty past its end.
fn read_at(data: &[u8], start: i128, n: i128) -> &[u8] {
    let len = data.len() as i128;
    if start >= len || n <= 0 {
        return &[];
    }
    let start = start.max(0);
    let end = (start + n).min(len);
    &data[start as usize..end as usize]
}

/// `io.BytesIO(central directory).read(n)`: short reads at the end.
struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> &'a [u8] {
        let end = self.pos.saturating_add(n).min(self.data.len());
        let s = &self.data[self.pos..end];
        self.pos = end;
        s
    }
}

/// The fields of the end record `zipfile` uses (`_ECD_SIZE`, `_ECD_OFFSET`, `_ECD_LOCATION`).
struct EndRecord {
    size: i128,
    offset: i128,
    location: i128,
}

/// `_EndRecData`; `Err` stands for `BadZipFile` (also for the `OSError` it maps to one).
fn end_record(data: &[u8]) -> Result<Option<EndRecord>, ()> {
    let filesize = data.len();
    if filesize >= SIZE_END {
        let rec = &data[filesize - SIZE_END..];
        if &rec[..4] == END_SIG && rec[20..22] == [0, 0] {
            let end = EndRecord {
                size: i128::from(u32_at(rec, 12)),
                offset: i128::from(u32_at(rec, 16)),
                location: (filesize - SIZE_END) as i128,
            };
            return end_record64(data, (filesize - SIZE_END) as i128, end).map(Some);
        }
    }
    let max_comment_start = filesize.saturating_sub(MAX_COMMENT + SIZE_END);
    let chunk = &data[max_comment_start..];
    let Some(start) = chunk.windows(4).rposition(|w| w == END_SIG) else {
        return Ok(None);
    };
    let rec = &chunk[start..];
    if rec.len() < SIZE_END {
        return Ok(None);
    }
    let end = EndRecord {
        size: i128::from(u32_at(rec, 12)),
        offset: i128::from(u32_at(rec, 16)),
        location: (max_comment_start + start) as i128,
    };
    end_record64(data, (max_comment_start + start) as i128, end).map(Some)
}

/// `_EndRecData64`: the ZIP64 records, when a locator precedes the end record.
fn end_record64(data: &[u8], offset: i128, end: EndRecord) -> Result<EndRecord, ()> {
    let mut offset = offset - SIZE_END64_LOCATOR;
    if offset < 0 {
        return Ok(end);
    }
    let loc = read_at(data, offset, SIZE_END64_LOCATOR);
    if loc.len() != SIZE_END64_LOCATOR as usize {
        return Err(());
    }
    if &loc[..4] != END64_LOCATOR_SIG {
        return Ok(end);
    }
    let (diskno, reloff, disks) = (u32_at(loc, 4), i128::from(u64_at(loc, 8)), u32_at(loc, 16));
    if diskno != 0 || disks > 1 {
        return Err(());
    }
    offset -= SIZE_END64;
    if reloff > offset {
        return Err(());
    }
    let mut extrasz = offset - reloff;
    let mut rec = read_at(data, reloff, SIZE_END64);
    if rec.len() != SIZE_END64 as usize {
        return Err(());
    }
    if &rec[..4] != END64_SIG && reloff != offset {
        // Prepended data: assume no zip64 extensible data.
        extrasz = 0;
        rec = read_at(data, offset, SIZE_END64);
        if rec.len() != SIZE_END64 as usize {
            return Err(());
        }
    }
    if &rec[..4] != END64_SIG {
        return Err(());
    }
    let sz = i128::from(u64_at(rec, 4));
    let dirsize = i128::from(u64_at(rec, 40));
    let diroffset = i128::from(u64_at(rec, 48));
    if diroffset + dirsize != reloff || sz + 12 != SIZE_END64 + extrasz {
        return Err(());
    }
    Ok(EndRecord {
        size: dirsize,
        offset: diroffset,
        location: offset - extrasz,
    })
}

/// `_sanitize_filename` on POSIX: cut at the first NUL.
fn sanitize(name: &str) -> String {
    match name.find('\0') {
        Some(i) => name[..i].to_string(),
        None => name.to_string(),
    }
}

fn decode_name(bytes: &[u8], utf8: bool) -> Result<String, ImportFailure> {
    if utf8 {
        String::from_utf8(bytes.to_vec()).map_err(|_| bad())
    } else {
        Ok(cp437_decode(bytes))
    }
}

/// `ZipInfo._decodeExtra`: ZIP64 sizes and offset, and the Info-ZIP Unicode Path field.
fn decode_extra(m: &mut Member, extra: &[u8], name_crc: u32) -> Result<(), ImportFailure> {
    let mut extra = extra;
    while extra.len() >= 4 {
        let (tp, ln) = (u16_at(extra, 0), usize::from(u16_at(extra, 2)));
        if ln + 4 > extra.len() {
            return Err(bad());
        }
        let mut field = &extra[4..ln + 4];
        if tp == 0x0001 {
            let take = |field: &mut &[u8]| -> Result<u64, ImportFailure> {
                if field.len() < 8 {
                    return Err(bad());
                }
                let v = u64_at(field, 0);
                *field = &field[8..];
                Ok(v)
            };
            if m.file_size == 0xFFFF_FFFF_FFFF_FFFF || m.file_size == 0xFFFF_FFFF {
                m.file_size = take(&mut field)?;
            }
            if m.compressed_size == 0xFFFF_FFFF {
                m.compressed_size = take(&mut field)?;
            }
            if m.header_offset == 0xFFFF_FFFF {
                m.header_offset = i128::from(take(&mut field)?);
            }
        } else if tp == 0x7075 {
            if field.len() < 5 {
                return Err(bad());
            }
            if field[0] == 1 && u32_at(field, 1) == name_crc {
                let name = std::str::from_utf8(&field[5..]).map_err(|_| bad())?;
                if !name.is_empty() {
                    m.name = sanitize(name);
                }
            }
        }
        extra = &extra[ln + 4..];
    }
    Ok(())
}

impl<'a> Archive<'a> {
    /// `data` opened as `zipfile.ZipFile` opens it; not a readable archive: `bad_file`.
    pub fn open(data: &'a [u8]) -> Result<Archive<'a>, ImportFailure> {
        let end = end_record(data).map_err(|_| bad())?.ok_or_else(bad)?;
        let concat = end.location - end.size - end.offset;
        let start_dir = end.offset + concat;
        if start_dir < 0 {
            return Err(bad());
        }
        let mut cd = Cursor {
            data: read_at(data, start_dir, end.size),
            pos: 0,
        };
        let mut members = Vec::new();
        let mut total: i128 = 0;
        while total < end.size {
            let h = cd.take(SIZE_CENTRAL);
            if h.len() != SIZE_CENTRAL || &h[..4] != CENTRAL_SIG {
                return Err(bad());
            }
            let flags = u16_at(h, 8);
            let (name_len, extra_len, comment_len) = (
                usize::from(u16_at(h, 28)),
                usize::from(u16_at(h, 30)),
                usize::from(u16_at(h, 32)),
            );
            let raw_name = cd.take(name_len);
            let name_crc = crc32(raw_name);
            let orig_name = decode_name(raw_name, flags & FLAG_UTF8 != 0)?;
            let extra = cd.take(extra_len);
            cd.take(comment_len);
            if h[6] > MAX_EXTRACT_VERSION {
                return Err(bad());
            }
            let mut m = Member {
                name: sanitize(&orig_name),
                orig_name,
                is_dir: false,
                flags,
                method: u16_at(h, 10),
                crc: u32_at(h, 16),
                compressed_size: u64::from(u32_at(h, 20)),
                file_size: u64::from(u32_at(h, 24)),
                header_offset: i128::from(u32_at(h, 42)),
                end_offset: 0,
            };
            decode_extra(&mut m, extra, name_crc)?;
            m.header_offset += concat;
            m.is_dir = m.name.ends_with('/');
            members.push(m);
            total += (SIZE_CENTRAL + name_len + extra_len + comment_len) as i128;
        }
        // `_end_offset`: walk the members by header offset from the back (stable sort).
        let mut order: Vec<usize> = (0..members.len()).collect();
        order.sort_by_key(|&i| members[i].header_offset);
        let mut end_offset = start_dir;
        for &i in order.iter().rev() {
            members[i].end_offset = end_offset;
            end_offset = members[i].header_offset;
        }
        Ok(Archive { data, members })
    }

    /// A member's bytes. Declared size above `limit` or output growing past it: `too_large`;
    /// corrupt, encrypted or unsupported member: `bad_file`.
    pub fn read(&self, member: &Member, limit: usize) -> Result<Vec<u8>, ImportFailure> {
        if member.file_size > limit as u64 {
            return Err(ImportFailure::new(
                FailureCode::TooLarge,
                "archive member too large",
            ));
        }
        let data = self.data;
        let pos = member.header_offset;
        if pos < 0 {
            return Err(bad());
        }
        let h = read_at(data, pos, SIZE_LOCAL as i128);
        if h.len() != SIZE_LOCAL || &h[..4] != LOCAL_SIG {
            return Err(bad());
        }
        let (name_len, extra_len) = (i128::from(u16_at(h, 26)), i128::from(u16_at(h, 28)));
        let raw_name = read_at(data, pos + SIZE_LOCAL as i128, name_len);
        let start = pos + SIZE_LOCAL as i128 + raw_name.len() as i128 + extra_len;
        if member.flags & (FLAG_COMPRESSED_PATCH | FLAG_STRONG_ENCRYPTION) != 0 {
            return Err(bad());
        }
        if decode_name(raw_name, u16_at(h, 6) & FLAG_UTF8 != 0)? != member.orig_name {
            return Err(bad());
        }
        let compressed = i128::from(member.compressed_size);
        if start + compressed > member.end_offset && member.end_offset != member.header_offset {
            // Overlapping members (possible zip bomb).
            return Err(bad());
        }
        if member.flags & FLAG_ENCRYPTED != 0 {
            return Err(bad());
        }
        let input = read_at(data, start, compressed);
        let truncated = (input.len() as i128) < compressed;
        let file_size = member.file_size as usize;
        let out = match member.method {
            STORED => {
                let want = member.compressed_size.min(member.file_size) as usize;
                // ZipExtFile raises EOFError when a read of the member returns nothing.
                if (compressed > 0 && input.is_empty()) || input.len() < want {
                    return Err(bad());
                }
                input[..want].to_vec()
            }
            DEFLATED => {
                if compressed > 0 && input.is_empty() {
                    return Err(bad());
                }
                inflate(input, file_size, truncated)?
            }
            // bzip2, lzma, zstd and unknown methods.
            _ => return Err(bad()),
        };
        if crc32(&out) != member.crc {
            return Err(bad());
        }
        Ok(out)
    }
}

/// Raw deflate as `ZipExtFile` reads it: output stopped at `file_size` (the rest is not
/// decoded, so corruption after that point goes unseen; zlib may still see it inside its last
/// 64 KiB window), the partial output of an incomplete stream once all compressed bytes are
/// consumed, an archive cut short or corrupt data: `bad_file`.
fn inflate(input: &[u8], file_size: usize, truncated: bool) -> Result<Vec<u8>, ImportFailure> {
    let mut decomp = Box::<DecompressorOxide>::default();
    let flags = inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF;
    let mut out = vec![0u8; file_size.min(input.len().saturating_mul(4).max(1 << 16))];
    let (mut in_pos, mut out_pos) = (0usize, 0usize);
    loop {
        let (status, used_in, used_out) =
            decompress(&mut decomp, &input[in_pos..], &mut out, out_pos, flags);
        in_pos += used_in;
        out_pos += used_out;
        match status {
            TINFLStatus::Done => break,
            TINFLStatus::HasMoreOutput => {
                if out.len() >= file_size {
                    break;
                }
                let grown = out.len().saturating_mul(2).min(file_size);
                out.resize(grown, 0);
            }
            TINFLStatus::FailedCannotMakeProgress | TINFLStatus::NeedsMoreInput => {
                if truncated {
                    return Err(bad());
                }
                break;
            }
            _ => return Err(bad()),
        }
    }
    out.truncate(out_pos);
    Ok(out)
}

/// CRC-32 (IEEE 802.3), as ZIP uses it.
pub fn crc32(data: &[u8]) -> u32 {
    const TABLE: [u32; 256] = {
        let mut t = [0u32; 256];
        let mut i = 0;
        while i < 256 {
            let mut c = i as u32;
            let mut k = 0;
            while k < 8 {
                c = if c & 1 != 0 {
                    0xEDB8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
                k += 1;
            }
            t[i] = c;
            i += 1;
        }
        t
    };
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c = TABLE[((c ^ u32::from(b)) & 0xFF) as usize] ^ (c >> 8);
    }
    c ^ 0xFFFF_FFFF
}

/// Code page 437, bytes 0x80-0xFF (CPython's `cp437` codec; the low half is ASCII).
const CP437_HIGH: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{a0}";

/// A name without the UTF-8 flag, decoded as code page 437 (the `zipfile` default).
pub fn cp437_decode(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|&b| {
            if b < 0x80 {
                char::from(b)
            } else {
                CP437_HIGH
                    .chars()
                    .nth(usize::from(b - 0x80))
                    .unwrap_or('\u{fffd}')
            }
        })
        .collect()
}

/// An archive writer for the tests of this crate.
#[cfg(test)]
pub(crate) mod testzip {
    use super::*;

    /// A minimal archive writer for the tests: (name, method, payload, declared size).
    pub struct Entry<'n> {
        pub name: &'n [u8],
        pub flags: u16,
        pub method: u16,
        pub payload: Vec<u8>,
        pub crc: u32,
        pub file_size: u32,
        pub extra: Vec<u8>,
    }

    pub fn entry<'n>(name: &'n [u8], content: &[u8]) -> Entry<'n> {
        Entry {
            name,
            flags: 0,
            method: STORED,
            payload: content.to_vec(),
            crc: crc32(content),
            file_size: content.len() as u32,
            extra: Vec::new(),
        }
    }

    pub fn deflated<'n>(name: &'n [u8], content: &[u8]) -> Entry<'n> {
        Entry {
            method: DEFLATED,
            payload: miniz_oxide::deflate::compress_to_vec(content, 6),
            ..entry(name, content)
        }
    }

    pub fn archive(entries: &[Entry<'_>], prefix: &[u8], comment: &[u8]) -> Vec<u8> {
        let mut out = prefix.to_vec();
        let mut central = Vec::new();
        for e in entries {
            let offset = (out.len() - prefix.len()) as u32;
            out.extend_from_slice(LOCAL_SIG);
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&e.flags.to_le_bytes());
            out.extend_from_slice(&e.method.to_le_bytes());
            out.extend_from_slice(&[0; 4]);
            out.extend_from_slice(&e.crc.to_le_bytes());
            out.extend_from_slice(&(e.payload.len() as u32).to_le_bytes());
            out.extend_from_slice(&e.file_size.to_le_bytes());
            out.extend_from_slice(&(e.name.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(e.name);
            out.extend_from_slice(&e.payload);
            central.extend_from_slice(CENTRAL_SIG);
            central.extend_from_slice(&[20, 0, 20, 0]);
            central.extend_from_slice(&e.flags.to_le_bytes());
            central.extend_from_slice(&e.method.to_le_bytes());
            central.extend_from_slice(&[0; 4]);
            central.extend_from_slice(&e.crc.to_le_bytes());
            central.extend_from_slice(&(e.payload.len() as u32).to_le_bytes());
            central.extend_from_slice(&e.file_size.to_le_bytes());
            central.extend_from_slice(&(e.name.len() as u16).to_le_bytes());
            central.extend_from_slice(&(e.extra.len() as u16).to_le_bytes());
            central.extend_from_slice(&[0; 10]);
            central.extend_from_slice(&offset.to_le_bytes());
            central.extend_from_slice(e.name);
            central.extend_from_slice(&e.extra);
        }
        let cd_offset = (out.len() - prefix.len()) as u32;
        out.extend_from_slice(&central);
        out.extend_from_slice(END_SIG);
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(central.len() as u32).to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&(comment.len() as u16).to_le_bytes());
        out.extend_from_slice(comment);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::testzip::*;
    use super::*;

    fn read_all(data: &[u8]) -> Result<Vec<(String, Vec<u8>)>, ImportFailure> {
        let a = Archive::open(data)?;
        a.members
            .iter()
            .map(|m| Ok((m.name.clone(), a.read(m, 1 << 20)?)))
            .collect()
    }

    #[test]
    fn crc_and_cp437() {
        assert_eq!(crc32(b""), 0);
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(cp437_decode(b"a\x80\x9b\xe1\xff"), "aÇ¢ß\u{a0}");
        assert_eq!(CP437_HIGH.chars().count(), 128);
    }

    #[test]
    fn reads_stored_and_deflated_members() {
        let text = b"<score-partwise/>".repeat(100);
        let data = archive(
            &[entry(b"a.xml", b"hello"), deflated(b"dir/b.xml", &text)],
            b"",
            b"",
        );
        let got = read_all(&data).unwrap();
        assert_eq!(got[0], ("a.xml".to_string(), b"hello".to_vec()));
        assert_eq!(got[1], ("dir/b.xml".to_string(), text));
    }

    #[test]
    fn finds_the_end_record_through_comments_and_prepended_data() {
        let data = archive(&[entry(b"a.xml", b"x")], b"PREFIXDATA", b"a comment PK");
        let a = Archive::open(&data).unwrap();
        assert_eq!(a.members[0].header_offset, 10);
        assert_eq!(a.read(&a.members[0], 10).unwrap(), b"x");
    }

    #[test]
    fn names_and_flags() {
        let mut e = entry(b"caf\x82.xml", b"x");
        let data = archive(&[e], b"", b"");
        assert_eq!(Archive::open(&data).unwrap().members[0].name, "café.xml");
        e = entry("café.xml".as_bytes(), b"x");
        e.flags = FLAG_UTF8;
        let data = archive(&[e], b"", b"");
        assert_eq!(read_all(&data).unwrap()[0].0, "café.xml");
        let mut e = entry(b"bad\xff", b"x");
        e.flags = FLAG_UTF8;
        assert!(Archive::open(&archive(&[e], b"", b"")).is_err());
        let data = archive(&[entry(b"a.xml\0junk", b"x"), entry(b"d/", b"")], b"", b"");
        let a = Archive::open(&data).unwrap();
        assert_eq!(a.members[0].name, "a.xml");
        assert!(a.members[1].is_dir && !a.members[0].is_dir);
        // Info-ZIP Unicode Path field with the matching name CRC.
        let mut e = entry(b"x.xml", b"x");
        let mut extra = vec![0x75, 0x70, 0, 0, 1];
        extra.extend_from_slice(&crc32(b"x.xml").to_le_bytes());
        extra.extend_from_slice("ü.xml".as_bytes());
        let ln = (extra.len() - 4) as u16;
        extra[2..4].copy_from_slice(&ln.to_le_bytes());
        e.extra = extra;
        let a_data = archive(&[e], b"", b"");
        let a = Archive::open(&a_data).unwrap();
        assert_eq!(a.members[0].name, "ü.xml");
        assert_eq!(a.read(&a.members[0], 10).unwrap(), b"x");
    }

    #[test]
    fn refuses_broken_members() {
        let mut e = entry(b"a.xml", b"hello");
        e.crc ^= 1;
        assert!(read_all(&archive(&[e], b"", b"")).is_err());
        let mut e = entry(b"a.xml", b"hello");
        e.flags = FLAG_ENCRYPTED;
        assert!(read_all(&archive(&[e], b"", b"")).is_err());
        let mut e = entry(b"a.xml", b"hello");
        e.method = 12; // bzip2
        assert!(read_all(&archive(&[e], b"", b"")).is_err());
        let mut e = deflated(b"a.xml", b"hello hello hello");
        e.payload = vec![0xFF; 8];
        assert!(read_all(&archive(&[e], b"", b"")).is_err());
        assert!(Archive::open(b"PK\x03\x04 not an archive").is_err());
        // Declared size above the limit: too_large before anything is read.
        let data = archive(&[entry(b"a.xml", b"hello")], b"", b"");
        let a = Archive::open(&data).unwrap();
        assert_eq!(
            a.read(&a.members[0], 4).unwrap_err().code,
            FailureCode::TooLarge
        );
    }

    #[test]
    fn output_is_cut_at_the_declared_size() {
        let mut e = deflated(b"a.xml", b"hello world");
        e.file_size = 5;
        e.crc = crc32(b"hello");
        assert_eq!(read_all(&archive(&[e], b"", b"")).unwrap()[0].1, b"hello");
        let mut e = entry(b"a.xml", b"hello world");
        e.file_size = 5;
        e.crc = crc32(b"hello");
        assert_eq!(read_all(&archive(&[e], b"", b"")).unwrap()[0].1, b"hello");
    }
}
