//! The .mscz container: a ZIP archive of stored (uncompressed) members with CRC-32, which
//! MuseScore reads like deflated ones. The reader exists for tests and round trips and
//! accepts only what [`write`] produces.

const LOCAL: u32 = 0x0403_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const END: u32 = 0x0605_4b50;
/// 1980-01-01 00:00, the earliest DOS time, so equal input gives equal bytes.
const DOS_TIME: u16 = 0;
const DOS_DATE: u16 = (1 << 5) | 1;

fn crc_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    for (i, slot) in t.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *slot = c;
    }
    t
}

/// CRC-32 (IEEE 802.3, as ZIP uses it).
pub fn crc32(data: &[u8]) -> u32 {
    let t = crc_table();
    let mut c = 0xFFFF_FFFFu32;
    for b in data {
        c = t[((c ^ *b as u32) & 0xFF) as usize] ^ (c >> 8);
    }
    c ^ 0xFFFF_FFFF
}

fn u16le(o: &mut Vec<u8>, v: u16) {
    o.extend_from_slice(&v.to_le_bytes());
}

fn u32le(o: &mut Vec<u8>, v: u32) {
    o.extend_from_slice(&v.to_le_bytes());
}

/// Largest archive [`write`] makes (no ZIP64).
pub const MAX_ARCHIVE_BYTES: usize = 0xFFFF_0000;

/// The archive of `(name, bytes)` members in order; `None` when it would need ZIP64.
pub fn write(members: &[(&str, &[u8])]) -> Option<Vec<u8>> {
    let total: usize = members
        .iter()
        .map(|(n, d)| 100 + 2 * n.len() + d.len())
        .sum();
    if total > MAX_ARCHIVE_BYTES || members.len() > 0xFFFF {
        return None;
    }
    let mut out = Vec::with_capacity(total);
    let mut central = Vec::new();
    for (name, data) in members {
        let offset = out.len() as u32;
        let crc = crc32(data);
        let size = data.len() as u32;
        let header = |o: &mut Vec<u8>| {
            u16le(o, 10); // version needed: stored
            u16le(o, 0x0800); // UTF-8 names
            u16le(o, 0); // stored
            u16le(o, DOS_TIME);
            u16le(o, DOS_DATE);
            u32le(o, crc);
            u32le(o, size);
            u32le(o, size);
            u16le(o, name.len() as u16);
        };
        u32le(&mut out, LOCAL);
        header(&mut out);
        u16le(&mut out, 0); // extra
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);

        u32le(&mut central, CENTRAL);
        u16le(&mut central, 20); // made by: MS-DOS, 2.0
        header(&mut central);
        u16le(&mut central, 0); // extra
        u16le(&mut central, 0); // comment
        u16le(&mut central, 0); // disk
        u16le(&mut central, 0); // internal attributes
        u32le(&mut central, 0); // external attributes
        u32le(&mut central, offset);
        central.extend_from_slice(name.as_bytes());
    }
    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    out.extend_from_slice(&central);
    u32le(&mut out, END);
    u16le(&mut out, 0);
    u16le(&mut out, 0);
    u16le(&mut out, members.len() as u16);
    u16le(&mut out, members.len() as u16);
    u32le(&mut out, cd_size);
    u32le(&mut out, cd_offset);
    u16le(&mut out, 0);
    Some(out)
}

fn rd16(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn rd32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// The members of an archive of stored entries without comment, CRCs checked; `None` for
/// anything else.
pub fn read(b: &[u8]) -> Option<Vec<(String, Vec<u8>)>> {
    let end = b.len().checked_sub(22)?;
    if rd32(b, end)? != END {
        return None;
    }
    let count = rd16(b, end + 10)? as usize;
    let mut at = rd32(b, end + 16)? as usize;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        if rd32(b, at)? != CENTRAL || rd16(b, at + 10)? != 0 {
            return None;
        }
        let crc = rd32(b, at + 16)?;
        let size = rd32(b, at + 20)? as usize;
        let name_len = rd16(b, at + 28)? as usize;
        let extra = rd16(b, at + 30)? as usize;
        let comment = rd16(b, at + 32)? as usize;
        let local = rd32(b, at + 42)? as usize;
        let name = String::from_utf8(b.get(at + 46..at + 46 + name_len)?.to_vec()).ok()?;
        if rd32(b, local)? != LOCAL {
            return None;
        }
        let data_at = local + 30 + rd16(b, local + 26)? as usize + rd16(b, local + 28)? as usize;
        let data = b.get(data_at..data_at + size)?.to_vec();
        if crc32(&data) != crc {
            return None;
        }
        out.push((name, data));
        at += 46 + name_len + extra + comment;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_matches_the_standard_check_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn round_trips_members_in_order() {
        let a = b"<museScore/>".to_vec();
        let zip = write(&[("score.mscx", &a), ("META-INF/container.xml", b"")]).unwrap();
        let back = read(&zip).unwrap();
        assert_eq!(back.len(), 2);
        assert_eq!(back[0], ("score.mscx".to_string(), a));
        assert_eq!(back[1].0, "META-INF/container.xml");
        assert!(back[1].1.is_empty());
        // Deterministic.
        assert_eq!(
            zip,
            write(&[
                ("score.mscx", b"<museScore/>"),
                ("META-INF/container.xml", b"")
            ])
            .unwrap()
        );
    }

    #[test]
    fn rejects_corrupt_archives() {
        let mut zip = write(&[("a", b"hello")]).unwrap();
        assert!(read(&zip[..zip.len() - 1]).is_none());
        let at = zip.windows(5).position(|w| w == b"hello").unwrap();
        zip[at] = b'j';
        assert!(read(&zip).is_none());
    }
}
