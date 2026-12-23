//! Container handling: content sniffing, .mxl unpacking with size limits, XML decoding, and
//! bytes -> the `score-partwise` document.

use std::borrow::Cow;
use std::collections::HashMap;

use crate::failure::{FailureCode, ImportFailure};
use crate::text::{is_unicode_space, lowercase};
use crate::xml::{local, parse_xml, timewise_to_partwise, Doc};
use crate::zip::{Archive, Member};

pub const MAX_XML_BYTES: usize = 40 * 1024 * 1024;
pub const MAX_ZIP_MEMBERS: usize = 256;
pub const MAX_ZIP_RATIO: u64 = 200;
/// `META-INF/container.xml` read limit.
pub const MAX_CONTAINER_BYTES: usize = 1024 * 1024;

fn bad(detail: &str) -> ImportFailure {
    ImportFailure::new(FailureCode::BadFile, detail)
}

/// `is_zip`: a local file header at the start.
pub fn is_zip(data: &[u8]) -> bool {
    data.starts_with(b"PK\x03\x04")
}

/// UTF-8 with invalid sequences dropped (maximal subparts).
fn utf8_ignore(mut data: &[u8]) -> String {
    let mut out = String::new();
    loop {
        match std::str::from_utf8(data) {
            Ok(s) => {
                out.push_str(s);
                return out;
            }
            Err(e) => {
                let (good, rest) = data.split_at(e.valid_up_to());
                out.push_str(std::str::from_utf8(good).unwrap_or(""));
                match e.error_len() {
                    Some(n) => data = &rest[n..],
                    None => return out,
                }
            }
        }
    }
}

/// UTF-16 code units of `data`, little- or big-endian (an odd last byte left out).
fn utf16_units(data: &[u8], big_endian: bool) -> impl Iterator<Item = u16> + '_ {
    data.chunks_exact(2).map(move |p| {
        if big_endian {
            u16::from_be_bytes([p[0], p[1]])
        } else {
            u16::from_le_bytes([p[0], p[1]])
        }
    })
}

/// UTF-16 in the order of its BOM, else little-endian; unpaired surrogates and an odd last byte
/// dropped.
fn utf16_ignore(data: &[u8]) -> String {
    let (body, big) = match data {
        [0xFF, 0xFE, rest @ ..] => (rest, false),
        [0xFE, 0xFF, rest @ ..] => (rest, true),
        _ => (data, false),
    };
    char::decode_utf16(utf16_units(body, big))
        .filter_map(Result::ok)
        .collect()
}

/// Whether `text` holds `<\s*score-(partwise|timewise)[\s>]`, `\s` being Unicode whitespace.
fn has_score_tag(text: &str) -> bool {
    let cs: Vec<char> = text.chars().collect();
    let at = |i: usize, w: &str| {
        w.chars()
            .enumerate()
            .all(|(k, c)| cs.get(i + k) == Some(&c))
    };
    for (i, &c) in cs.iter().enumerate() {
        if c != '<' {
            continue;
        }
        let mut j = i + 1;
        while j < cs.len() && is_unicode_space(cs[j]) {
            j += 1;
        }
        if (at(j, "score-partwise") || at(j, "score-timewise"))
            && cs
                .get(j + 14)
                .is_some_and(|&c| c == '>' || is_unicode_space(c))
        {
            return true;
        }
    }
    false
}

/// `looks_like_musicxml`: `<\s*score-(partwise|timewise)[\s>]` in the first 8 KiB read as
/// UTF-8, then as UTF-16 (BOM, else little-endian), errors ignored.
pub fn looks_like_musicxml(data: &[u8]) -> bool {
    let head = &data[..data.len().min(8192)];
    has_score_tag(&utf8_ignore(head)) || has_score_tag(&utf16_ignore(head))
}

/// `score_import.sniff`: `"midi"`, `"mxl"`, `"musicxml"` or `None`, from the content only.
pub fn sniff(data: &[u8]) -> Option<&'static str> {
    if data.starts_with(b"MThd") {
        Some("midi")
    } else if is_zip(data) {
        Some("mxl")
    } else if looks_like_musicxml(data) {
        Some("musicxml")
    } else {
        None
    }
}

/// `posixpath.normpath` (for a path without leading slashes).
fn normpath(path: &str) -> String {
    if path.is_empty() {
        return ".".to_string();
    }
    let initial = if path.starts_with("//") && !path.starts_with("///") {
        2
    } else if path.starts_with('/') {
        1
    } else {
        0
    };
    let mut comps: Vec<&str> = Vec::new();
    for comp in path.split('/') {
        if comp.is_empty() || comp == "." {
            continue;
        }
        if comp != ".." || (initial == 0 && comps.is_empty()) || comps.last() == Some(&"..") {
            comps.push(comp);
        } else if !comps.is_empty() {
            comps.pop();
        }
    }
    let out = format!("{}{}", "/".repeat(initial), comps.join("/"));
    if out.is_empty() {
        ".".to_string()
    } else {
        out
    }
}

/// A safe member name: no absolute, backslash, drive or `..` paths.
pub fn safe_member_name(name: &str) -> bool {
    if name.is_empty() || name.starts_with('/') || name.contains('\\') || name.contains(':') {
        return false;
    }
    let norm = normpath(name);
    !(norm.starts_with("..") || format!("/{norm}/").contains("/../"))
}

/// `unpack_mxl`: the score document of a compressed MusicXML file.
pub fn unpack_mxl(data: &[u8]) -> Result<Vec<u8>, ImportFailure> {
    let zf = Archive::open(data).map_err(|_| bad("not a valid .mxl archive"))?;
    if zf.members.len() > MAX_ZIP_MEMBERS {
        return Err(bad("too many archive members"));
    }
    let total: u128 = zf.members.iter().map(|m| u128::from(m.file_size)).sum();
    if total > 2 * MAX_XML_BYTES as u128
        || (!data.is_empty() && total > u128::from(MAX_ZIP_RATIO) * data.len() as u128)
    {
        return Err(ImportFailure::new(
            FailureCode::TooLarge,
            "archive expands too much",
        ));
    }
    // Later members of the same name win.
    let mut by_name: HashMap<&str, &Member> = HashMap::new();
    for m in zf.members.iter().filter(|m| !m.is_dir) {
        by_name.insert(m.name.as_str(), m);
    }
    let mut target: Option<String> = None;
    if let Some(cont) = by_name.get("META-INF/container.xml") {
        let doc = parse_bytes(&zf.read(cont, MAX_CONTAINER_BYTES)?)?;
        for rf in doc.el(doc.root()).iter() {
            let Some(path) = rf.get("full-path").filter(|p| !p.is_empty()) else {
                continue;
            };
            if local(rf.tag()) != "rootfile" {
                continue;
            }
            let mt = rf.get("media-type").unwrap_or("");
            if !mt.is_empty() && !mt.contains("musicxml") && !mt.ends_with("xml") {
                continue;
            }
            target = Some(path.to_string());
            break;
        }
    }
    if target.is_none() {
        let mut cands: Vec<&str> = by_name
            .keys()
            .copied()
            .filter(|n| {
                let lower = lowercase(n);
                !n.starts_with("META-INF/")
                    && (lower.ends_with(".xml") || lower.ends_with(".musicxml"))
            })
            .collect();
        cands.sort_by(|a, b| (a.matches('/').count(), a).cmp(&(b.matches('/').count(), b)));
        target = cands.first().map(|s| s.to_string());
    }
    let member = target
        .filter(|t| safe_member_name(t))
        .and_then(|t| by_name.get(t.as_str()).copied())
        .ok_or_else(|| bad("no score in the archive"))?;
    zf.read(member, MAX_XML_BYTES)
}

/// The 8-bit decoders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Codec {
    Utf8,
    Latin1,
    /// Also a CPython `utf_8` alias that is not expat's own `UTF-8`: pyexpat's single-byte
    /// table of a UTF-8 decode marks every byte above 0x7F invalid.
    Ascii,
    Cp1252,
}

/// cp1252 bytes 0x80-0x9F (`None`: undefined, which pyexpat marks invalid).
const CP1252_C1: [Option<char>; 32] = [
    Some('€'),
    None,
    Some('‚'),
    Some('ƒ'),
    Some('„'),
    Some('…'),
    Some('†'),
    Some('‡'),
    Some('ˆ'),
    Some('‰'),
    Some('Š'),
    Some('‹'),
    Some('Œ'),
    None,
    Some('Ž'),
    None,
    None,
    Some('‘'),
    Some('’'),
    Some('“'),
    Some('”'),
    Some('•'),
    Some('–'),
    Some('—'),
    Some('˜'),
    Some('™'),
    Some('š'),
    Some('›'),
    Some('œ'),
    None,
    Some('ž'),
    Some('Ÿ'),
];

/// An encoding name expat does not know, as pyexpat resolves it through CPython's codec
/// registry (`_Py_normalize_encoding`, then `encodings.aliases`); `None`: any other codec
/// (`bad_file`).
fn codec_by_alias(name: &str) -> Option<Codec> {
    let mut norm = String::new();
    let mut punct = false;
    for b in name.bytes() {
        if b.is_ascii_alphanumeric() || b == b'.' {
            if punct && !norm.is_empty() {
                norm.push('_');
            }
            punct = false;
            norm.push(char::from(b.to_ascii_lowercase()));
        } else {
            punct = true;
        }
    }
    let alias = |n: &str| match n {
        "8859" | "cp819" | "csisolatin1" | "ibm819" | "iso8859" | "iso8859_1" | "iso_8859_1"
        | "iso_8859_1_1987" | "iso_ir_100" | "l1" | "latin" | "latin1" => Some(Codec::Latin1),
        "646" | "ansi_x3.4_1968" | "ansi_x3.4_1986" | "ansi_x3_4_1968" | "cp367" | "csascii"
        | "ibm367" | "iso646_us" | "iso_646.irv_1991" | "iso_ir_6" | "us" | "us_ascii" => {
            Some(Codec::Ascii)
        }
        "1252" | "windows_1252" => Some(Codec::Cp1252),
        "cp65001" | "u8" | "utf" | "utf8" | "utf8_ucs2" | "utf8_ucs4" => Some(Codec::Ascii),
        _ => None,
    };
    let module = |n: &str| match n {
        "latin_1" => Some(Codec::Latin1),
        "ascii" => Some(Codec::Ascii),
        "cp1252" => Some(Codec::Cp1252),
        "utf_8" => Some(Codec::Ascii),
        _ => None,
    };
    // CPython's `encodings.search_function`: the alias of the name or of the name with its dots as
    // underscores, else the name itself as a module (never one with a dot).
    alias(&norm)
        .or_else(|| alias(&norm.replace('.', "_")))
        .or_else(|| {
            if norm.contains('.') {
                None
            } else {
                module(&norm)
            }
        })
}

fn is_xml_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n')
}

/// The `encoding` of an XML declaration at the start of `text` (expat's `doParseXmlDecl`),
/// `Ok(None)` without a declaration or without the pseudo-attribute, `Err` for a malformed
/// declaration.
fn declared_encoding(text: &str) -> Result<Option<String>, ()> {
    let Some(rest) = text.strip_prefix("<?xml") else {
        return Ok(None);
    };
    if !rest.starts_with(is_xml_space) {
        return Ok(None);
    }
    let end = rest.find("?>").ok_or(())?;
    let content: Vec<char> = rest[..end].chars().collect();
    let mut i = 0;
    let mut attrs: Vec<(String, String)> = Vec::new();
    loop {
        if i == content.len() {
            break;
        }
        if !is_xml_space(content[i]) {
            return Err(());
        }
        while i < content.len() && is_xml_space(content[i]) {
            i += 1;
        }
        if i == content.len() {
            break;
        }
        let start = i;
        while i < content.len() && content[i] != '=' && !is_xml_space(content[i]) {
            if !content[i].is_ascii() {
                return Err(());
            }
            i += 1;
        }
        let name: String = content[start..i].iter().collect();
        while i < content.len() && is_xml_space(content[i]) {
            i += 1;
        }
        if name.is_empty() || content.get(i) != Some(&'=') {
            return Err(());
        }
        i += 1;
        while i < content.len() && is_xml_space(content[i]) {
            i += 1;
        }
        let quote = match content.get(i) {
            Some(&q @ ('"' | '\'')) => q,
            _ => return Err(()),
        };
        i += 1;
        let start = i;
        while content.get(i) != Some(&quote) {
            match content.get(i) {
                Some(c) if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') => i += 1,
                _ => return Err(()),
            }
        }
        attrs.push((name, content[start..i].iter().collect()));
        i += 1;
    }
    let mut it = attrs.into_iter().peekable();
    if it.next().map(|(n, _)| n).as_deref() != Some("version") {
        return Err(());
    }
    let mut encoding = None;
    if let Some((_, v)) = it.next_if(|(n, _)| n == "encoding") {
        if !v.starts_with(|c: char| c.is_ascii_alphabetic()) {
            return Err(());
        }
        encoding = Some(v);
    }
    if let Some((_, v)) = it.next_if(|(n, _)| n == "standalone") {
        if v != "yes" && v != "no" {
            return Err(());
        }
    }
    if it.next().is_some() {
        return Err(());
    }
    Ok(encoding)
}

fn decode_8bit(data: &[u8], codec: Codec) -> Option<String> {
    match codec {
        Codec::Utf8 => std::str::from_utf8(data).ok().map(str::to_string),
        Codec::Latin1 => Some(data.iter().map(|&b| char::from(b)).collect()),
        Codec::Ascii => data
            .is_ascii()
            .then(|| data.iter().map(|&b| char::from(b)).collect()),
        Codec::Cp1252 => data
            .iter()
            .map(|&b| match b {
                0x80..=0x9F => CP1252_C1[usize::from(b - 0x80)],
                _ => Some(char::from(b)),
            })
            .collect(),
    }
}

/// Bytes -> text as expat would read them (BOM, `<?` byte pattern, declared encoding); the
/// 8-bit codecs below and UTF-16, anything else `bad_file`.
pub fn decode_xml(data: &[u8]) -> Result<String, ImportFailure> {
    let invalid = || bad("invalid XML");
    // expat's initScan: BOMs, then a zero byte in the first two marks UTF-16.
    let utf16 = match data {
        [0xFE, 0xFF, rest @ ..] => Some((rest, true)),
        [0xFF, 0xFE, rest @ ..] => Some((rest, false)),
        [0xEF, 0xBB, 0xBF, ..] => None,
        [0, _, ..] => Some((data, true)),
        [_, 0, ..] => Some((data, false)),
        _ => None,
    };
    if let Some((body, big)) = utf16 {
        if body.len() % 2 != 0 {
            return Err(invalid());
        }
        let text: String = char::decode_utf16(utf16_units(body, big))
            .collect::<Result<_, _>>()
            .map_err(|_| invalid())?;
        return match declared_encoding(&text).map_err(|_| invalid())? {
            None => Ok(text),
            Some(enc) => {
                let enc = enc.to_ascii_uppercase();
                if enc == "UTF-16" || enc == if big { "UTF-16BE" } else { "UTF-16LE" } {
                    Ok(text)
                } else {
                    // Another encoding than the one the bytes are in: expat's "incorrect
                    // encoding", or an 8-bit decoder over UTF-16 bytes (NUL characters).
                    Err(invalid())
                }
            }
        };
    }
    let body = data.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(data);
    // The declaration is ASCII by its grammar; its bytes are read one to one.
    let head: String = if body.starts_with(b"<?xml") {
        let end = body
            .windows(2)
            .position(|w| w == b"?>")
            .map_or(body.len(), |p| p + 2);
        body[..end].iter().map(|&b| char::from(b)).collect()
    } else {
        String::new()
    };
    let codec = match declared_encoding(&head).map_err(|_| invalid())? {
        None => Codec::Utf8,
        Some(enc) => match enc.to_ascii_uppercase().as_str() {
            "UTF-8" => Codec::Utf8,
            "ISO-8859-1" => Codec::Latin1,
            "US-ASCII" => Codec::Ascii,
            "UTF-16" | "UTF-16BE" | "UTF-16LE" => return Err(invalid()),
            _ => codec_by_alias(&enc).ok_or_else(|| bad("unsupported XML encoding"))?,
        },
    };
    decode_8bit(body, codec).ok_or_else(invalid)
}

/// Parses bytes: the entity check on the raw bytes, then decoding and parsing.
fn parse_bytes(data: &[u8]) -> Result<Doc, ImportFailure> {
    // ElementTree never fetches external entities; entity declarations (the only way to an
    // expansion bomb) have no place in MusicXML. Checked byte for byte, comments included.
    let head = &data[..data.len().min(65536)];
    let has = |pat: &[u8]| head.windows(pat.len()).any(|w| w == pat);
    if has(b"<!ENTITY") || has(b"<\x00!\x00E\x00N\x00T") {
        return Err(bad("entity declarations are not allowed"));
    }
    parse_xml(&decode_xml(data)?)
}

/// `load_score_element`: .musicxml/.xml/.mxl bytes -> the document, its root the
/// `score-partwise` element (timewise converted); otherwise `bad_file` / `too_large`.
pub fn load_score_element(data: &[u8]) -> Result<Doc, ImportFailure> {
    let data: Cow<[u8]> = if is_zip(data) {
        Cow::Owned(unpack_mxl(data)?)
    } else {
        Cow::Borrowed(data)
    };
    if data.len() > MAX_XML_BYTES {
        return Err(ImportFailure::new(
            FailureCode::TooLarge,
            "score document too large",
        ));
    }
    let mut doc = parse_bytes(&data)?;
    if doc.el(doc.root()).tag() == "score-timewise" {
        timewise_to_partwise(&mut doc);
    }
    if doc.el(doc.root()).tag() != "score-partwise" {
        return Err(bad("not a MusicXML score"));
    }
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zip::testzip::{archive, deflated, entry};

    const SCORE: &[u8] = b"<score-partwise version='4.0'><part-list/></score-partwise>";

    fn utf16(s: &str, big: bool, bom: bool) -> Vec<u8> {
        let mut out = Vec::new();
        if bom {
            out.extend_from_slice(if big { &[0xFE, 0xFF] } else { &[0xFF, 0xFE] });
        }
        for u in s.encode_utf16() {
            out.extend_from_slice(&if big {
                u.to_be_bytes()
            } else {
                u.to_le_bytes()
            });
        }
        out
    }

    #[test]
    fn sniffs_file_kinds() {
        assert_eq!(sniff(b"MThd\0\0\0\x06"), Some("midi"));
        assert_eq!(sniff(b"PK\x03\x04rest"), Some("mxl"));
        assert_eq!(
            sniff(b"<?xml version=\"1.0\"?>\n<score-partwise>"),
            Some("musicxml")
        );
        assert_eq!(sniff(b""), None);
        let cases: [(&[u8], bool); 8] = [
            (&utf16("<score-timewise\n>", false, true), true),
            (&utf16("<score-partwise>", false, false), true),
            (&utf16("<score-partwise>", true, false), false),
            (b"<score-partwisex>", false),
            (b"<\xe2\x82score-partwise >", true),
            ("<\u{3000}score-timewise\u{2028}".as_bytes(), true),
            (b"\xff\xfe<\x00s", false),
            (b"<score-partwise", false),
        ];
        for (data, want) in cases {
            assert_eq!(looks_like_musicxml(data), want, "{data:?}");
        }
        assert!(is_zip(b"PK\x03\x04") && !is_zip(b"PK\x05\x06"));
    }

    #[test]
    fn safe_member_names() {
        let cases = [
            ("a.xml", true),
            ("/a", false),
            ("\\a", false),
            ("a\\b", false),
            ("c:x", false),
            ("../a", false),
            ("a/../../b", false),
            ("a/../b", true),
            ("..a", false),
            ("./a", true),
            ("a//b", true),
            ("", false),
            ("a/..", true),
            ("x/./../..", false),
            ("...", false),
            ("a/b/../../..", false),
            ("//a", false),
            ("a/./b/", true),
            ("b/..", true),
        ];
        for (name, want) in cases {
            assert_eq!(safe_member_name(name), want, "{name}");
        }
    }

    #[test]
    fn decodes_as_expat_reads() {
        let ok = |data: &[u8]| decode_xml(data).ok();
        assert_eq!(ok(b"<a>\xc3\xa9</a>").as_deref(), Some("<a>é</a>"));
        assert_eq!(ok(b"\xef\xbb\xbf<a/>").as_deref(), Some("<a/>"));
        assert!(ok(b"<a>\xe9</a>").is_none());
        // Declared encodings, as pyexpat reads them.
        let decl = |enc: &str, body: &[u8]| {
            let mut d = format!("<?xml version=\"1.0\" encoding=\"{enc}\"?><a>").into_bytes();
            d.extend_from_slice(body);
            d.extend_from_slice(b"</a>");
            decode_xml(&d)
                .ok()
                .map(|t| t[t.find("<a>").unwrap() + 3..t.len() - 4].to_string())
        };
        assert_eq!(decl("ISO-8859-1", b"\xe9\x85").as_deref(), Some("é\u{85}"));
        assert_eq!(decl("latin1", b"\xe9").as_deref(), Some("é"));
        assert_eq!(decl("windows-1252", b"\x80").as_deref(), Some("€"));
        assert_eq!(decl("WINDOWS_1252", b"\x9f").as_deref(), Some("Ÿ"));
        assert_eq!(decl("windows-1252", b"\x81"), None);
        assert_eq!(decl("us-ascii", b"\xe9"), None);
        assert_eq!(decl("ASCII", b"e").as_deref(), Some("e"));
        // CPython's utf_8 aliases go through pyexpat's single-byte table: ASCII only.
        assert_eq!(decl("utf8", b"e").as_deref(), Some("e"));
        assert_eq!(decl("utf8", b"\xc3\xa9"), None);
        assert_eq!(decl("UTF-8", b"\xc3\xa9").as_deref(), Some("é"));
        assert_eq!(decl("UTF-16", b"e"), None);
        assert_eq!(decl("koi8-r", b"e"), None);
        assert_eq!(decl("cp-1252", b"e"), None);
        assert_eq!(decl("Windows 1252", b"e"), None);
        assert_eq!(decl("1252", b"e"), None);
        // The UTF-8 BOM does not stop a declared ISO-8859-1.
        assert_eq!(
            ok(b"\xef\xbb\xbf<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><a>\xe9</a>")
                .map(|t| t.ends_with("<a>é</a>")),
            Some(true)
        );
        // UTF-16 by BOM or by a zero byte, the declaration agreeing.
        let doc = "<?xml version='1.0' encoding='UTF-16'?><a>é</a>";
        assert_eq!(ok(&utf16(doc, false, false)).as_deref(), Some(doc));
        assert_eq!(ok(&utf16(doc, true, false)).as_deref(), Some(doc));
        assert_eq!(
            ok(&utf16("<a>é</a>", false, true)).as_deref(),
            Some("<a>é</a>")
        );
        assert!(ok(&utf16(
            "<?xml version='1.0' encoding='UTF-16BE'?><a/>",
            false,
            false
        ))
        .is_none());
        assert!(ok(&utf16(
            "<?xml version='1.0' encoding='UTF-8'?><a/>",
            false,
            true
        ))
        .is_none());
        assert!(ok(&utf16("<a/>", false, true)[..7]).is_none());
        // Malformed declarations.
        assert!(ok(b"<?xml encoding=\"UTF-8\"?><a/>").is_none());
        assert!(ok(b"<?xml version=\"1.0\" standalone=\"yes\" encoding=\"UTF-8\"?><a/>").is_none());
        assert!(ok(b"<?xml version=\"1.0\" standalone=\"maybe\"?><a/>").is_none());
        assert!(ok(b"<?xml version=\"1.0\"").is_none());
        assert!(ok(b"<?xml version=\"1.0\"  encoding = 'UTF-8' ?><a/>").is_some());
        assert!(ok(b"<?xml\tversion=\"2.0\"?><a/>").is_some());
        assert!(ok(b"<?xmlfoo?><a/>").is_some());
    }

    #[test]
    fn loads_scores() {
        let doc = load_score_element(SCORE).unwrap();
        assert_eq!(doc.el(doc.root()).tag(), "score-partwise");
        let tw = b"<score-timewise><part-list/><measure><part id='P1'/></measure></score-timewise>";
        let doc = load_score_element(tw).unwrap();
        assert_eq!(doc.el(doc.root()).findall("part").count(), 1);
        let code = |data: &[u8]| load_score_element(data).unwrap_err().code;
        assert_eq!(code(b"<opus/>"), FailureCode::BadFile);
        assert_eq!(
            code(b"<!DOCTYPE a [<!ENTITY e 'x'>]><score-partwise/>"),
            FailureCode::BadFile
        );
        // The byte check also sees an entity declaration inside a comment.
        assert_eq!(
            code(b"<score-partwise><!-- <!ENTITY --></score-partwise>"),
            FailureCode::BadFile
        );
        assert_eq!(
            code(&utf16("<!-- <!ENTITY -->", false, true)),
            FailureCode::BadFile
        );
        assert_eq!(code(&vec![b' '; MAX_XML_BYTES + 1]), FailureCode::TooLarge);
    }

    #[test]
    fn unpacks_mxl() {
        let container = |path: &str, mt: &str| {
            format!(
                "<container xmlns='urn:oasis:names:tc:opendocument:xmlns:container'><rootfiles>\
                 <rootfile full-path='other.xml' media-type='image/png'/>\
                 <rootfile full-path='' media-type='application/vnd.recordare.musicxml+xml'/>\
                 <rootfile full-path='{path}' media-type='{mt}'/></rootfiles></container>"
            )
        };
        let c = container("score/s.musicxml", "application/vnd.recordare.musicxml");
        let data = archive(
            &[
                entry(b"META-INF/container.xml", c.as_bytes()),
                entry(b"a.xml", b"<wrong/>"),
                deflated(b"score/s.musicxml", SCORE),
            ],
            b"",
            b"",
        );
        assert_eq!(unpack_mxl(&data).unwrap(), SCORE);
        assert!(load_score_element(&data).is_ok());
        // Without container.xml: the shallowest .xml/.musicxml outside META-INF, then by name.
        let data = archive(
            &[
                entry(b"META-INF/x.xml", b"<wrong/>"),
                entry(b"d/a.xml", b"<wrong/>"),
                entry(b"b.MusicXML", SCORE),
                entry(b"c.xml", b"<wrong/>"),
                entry(b"dir/", b""),
            ],
            b"",
            b"",
        );
        assert_eq!(unpack_mxl(&data).unwrap(), SCORE);
        // A later member of the same name wins.
        let data = archive(
            &[entry(b"s.xml", b"<wrong/>"), entry(b"s.xml", SCORE)],
            b"",
            b"",
        );
        assert_eq!(unpack_mxl(&data).unwrap(), SCORE);
        let code = |data: &[u8]| unpack_mxl(data).unwrap_err().code;
        // An unsafe or missing target.
        let c = container("../s.xml", "");
        let data = archive(
            &[
                entry(b"META-INF/container.xml", c.as_bytes()),
                entry(b"../s.xml", SCORE),
            ],
            b"",
            b"",
        );
        assert_eq!(code(&data), FailureCode::BadFile);
        assert_eq!(
            code(&archive(&[entry(b"x.txt", SCORE)], b"", b"")),
            FailureCode::BadFile
        );
        assert_eq!(code(b"PK\x03\x04garbage"), FailureCode::BadFile);
        // Member count and expansion limits.
        let many: Vec<_> = (0..257).map(|_| entry(b"a.xml", b"")).collect();
        assert_eq!(code(&archive(&many, b"", b"")), FailureCode::BadFile);
        let mut big = deflated(b"s.xml", &vec![b' '; 300_000]);
        big.crc = 0;
        assert_eq!(code(&archive(&[big], b"", b"")), FailureCode::TooLarge);
    }
}
