//! The parsed document as a small owned element tree with `xml.etree` semantics, namespaces
//! stripped.
//!
//! roxmltree parses (read-only); the result is copied into a flat arena: tags are local names,
//! `text` is the character data before the first child element and `tail` the data after the
//! element up to its next sibling element, comments and processing instructions are dropped
//! and the text around them joined (ElementTree's default TreeBuilder). No recursion in
//! building, iterating or dropping, whatever the nesting depth.

use std::borrow::Cow;
use std::collections::HashMap;

use crate::failure::{FailureCode, ImportFailure};
use crate::unicode;

/// An element of a [`Doc`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ElId(u32);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    /// Local name (namespace stripped).
    pub tag: String,
    /// In document order; a namespaced attribute is keyed `{uri}name` as ElementTree does.
    pub attrib: Vec<(String, String)>,
    pub text: Option<String>,
    pub tail: Option<String>,
    pub children: Vec<ElId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Doc {
    nodes: Vec<Node>,
    root: ElId,
}

impl Doc {
    pub fn root(&self) -> ElId {
        self.root
    }

    pub fn el(&self, id: ElId) -> El<'_> {
        El { doc: self, id }
    }

    pub fn node(&self, id: ElId) -> &Node {
        &self.nodes[id.0 as usize]
    }

    /// `ET.Element(tag, attrib)`, not yet attached anywhere.
    pub fn new_element(&mut self, tag: &str, attrib: Vec<(String, String)>) -> ElId {
        let id = ElId(u32::try_from(self.nodes.len()).expect("element count fits u32"));
        self.nodes.push(Node {
            tag: tag.to_string(),
            attrib,
            text: None,
            tail: None,
            children: Vec::new(),
        });
        id
    }

    /// `parent.append(child)`: an element may end up under two parents, as in ElementTree.
    pub fn append(&mut self, parent: ElId, child: ElId) {
        self.nodes[parent.0 as usize].children.push(child);
    }
}

/// A borrowed element handle.
#[derive(Debug, Clone, Copy)]
pub struct El<'d> {
    doc: &'d Doc,
    id: ElId,
}

impl<'d> El<'d> {
    pub fn id(self) -> ElId {
        self.id
    }

    fn node(self) -> &'d Node {
        &self.doc.nodes[self.id.0 as usize]
    }

    pub fn tag(self) -> &'d str {
        &self.node().tag
    }

    /// `el.get(key)`.
    pub fn get(self, key: &str) -> Option<&'d str> {
        self.node()
            .attrib
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// `el.text` (`None` when there is no character data).
    pub fn text(self) -> Option<&'d str> {
        self.node().text.as_deref()
    }

    /// `el.tail`.
    pub fn tail(self) -> Option<&'d str> {
        self.node().tail.as_deref()
    }

    /// `len(el)`.
    pub fn len(self) -> usize {
        self.node().children.len()
    }

    /// `len(el) == 0`.
    pub fn is_empty(self) -> bool {
        self.node().children.is_empty()
    }

    /// `el[i]`.
    pub fn child(self, i: usize) -> Option<El<'d>> {
        self.node()
            .children
            .get(i)
            .map(|&id| El { doc: self.doc, id })
    }

    /// `for ch in el`.
    pub fn children(self) -> Children<'d> {
        Children {
            doc: self.doc,
            ids: self.node().children.iter(),
        }
    }

    /// `el.find(tag)`: the first child with that tag.
    pub fn find(self, tag: &str) -> Option<El<'d>> {
        self.children().find(|c| c.tag() == tag)
    }

    /// `el.findall(tag)`: the children with that tag.
    pub fn findall(self, tag: &'d str) -> FindAll<'d> {
        FindAll {
            children: self.children(),
            tag,
        }
    }

    /// `el.findtext(tag)`: `None` without such a child, `Some("")` when it has no text.
    pub fn findtext(self, tag: &str) -> Option<&'d str> {
        self.find(tag).map(|c| c.text().unwrap_or(""))
    }

    /// `el.iter()`: the element and its descendants in document order.
    pub fn iter(self) -> Descendants<'d> {
        Descendants {
            doc: self.doc,
            stack: vec![self.id],
        }
    }
}

pub struct Children<'d> {
    doc: &'d Doc,
    ids: std::slice::Iter<'d, ElId>,
}

impl<'d> Iterator for Children<'d> {
    type Item = El<'d>;
    fn next(&mut self) -> Option<El<'d>> {
        self.ids.next().map(|&id| El { doc: self.doc, id })
    }
}

pub struct FindAll<'d> {
    children: Children<'d>,
    tag: &'d str,
}

impl<'d> Iterator for FindAll<'d> {
    type Item = El<'d>;
    fn next(&mut self) -> Option<El<'d>> {
        let tag = self.tag;
        self.children.find(|c| c.tag() == tag)
    }
}

/// Preorder walk with an explicit stack.
pub struct Descendants<'d> {
    doc: &'d Doc,
    stack: Vec<ElId>,
}

impl<'d> Iterator for Descendants<'d> {
    type Item = El<'d>;
    fn next(&mut self) -> Option<El<'d>> {
        let id = self.stack.pop()?;
        let node = &self.doc.nodes[id.0 as usize];
        self.stack.extend(node.children.iter().rev());
        Some(El { doc: self.doc, id })
    }
}

/// The local name of a tag: the part after the last `}`.
pub fn local(tag: &str) -> &str {
    tag.rsplit('}').next().unwrap_or(tag)
}

/// Element nesting deeper than this is refused. roxmltree's parser recurses once per
/// level (about 0.7 KiB of stack in an optimized build, 17 KiB unoptimized), so a document
/// nesting deeper than [`INLINE_DEPTH`] is parsed on a thread whose stack is sized from the
/// depth the pre-scan measured; this bound keeps that stack within 200 MiB (optimized).
/// expat has no such bound; MusicXML files nest about ten deep.
pub const MAX_DEPTH: usize = 100_000;

/// Documents nesting at most this deep are parsed on the calling thread (an unoptimized build
/// overflows a 2 MiB thread stack at about 120 levels).
const INLINE_DEPTH: usize = 64;

/// Stack per nesting level reserved for roxmltree's recursion, about three times what it
/// takes (measured with roxmltree 0.21.1: 687 bytes optimized, 16.8 KiB unoptimized).
const STACK_PER_LEVEL: usize = if cfg!(debug_assertions) {
    48 * 1024
} else {
    2 * 1024
};

/// A byte of a name as the scan delimits it: ASCII name characters and every byte of a
/// non-ASCII character (whether that character may stand in a name is checked separately).
fn is_name_byte(c: u8) -> bool {
    c >= 0x80 || c.is_ascii_alphanumeric() || matches!(c, b'_' | b':' | b'.' | b'-')
}

/// Whether the name has a non-ASCII character expat refuses there. roxmltree takes the names
/// of XML 1.0 fifth edition, expat (CPython's pyexpat) only those of its fourth-edition tables,
/// a subset; ASCII characters both judge alike.
fn expat_refuses_name(name: &str) -> bool {
    name.chars().enumerate().any(|(k, c)| {
        !c.is_ascii()
            && !if k == 0 {
                unicode::expat_name_start(c)
            } else {
                unicode::expat_name(c)
            }
    })
}

/// Whether the character data holds a character reference that roxmltree reads as U+FFFD and
/// expat refuses: a surrogate or a value beyond U+10FFFF (roxmltree's own grammar: `&#x` with
/// lowercase `x`, ASCII digits, `;`; anything else malformed both refuse).
fn bad_char_ref(text: &str) -> bool {
    let b = text.as_bytes();
    let mut k = 0;
    while let Some(p) = b
        .get(k..)
        .and_then(|r| r.windows(2).position(|w| w == b"&#"))
    {
        let mut j = k + p + 2;
        let hex = b.get(j) == Some(&b'x');
        if hex {
            j += 1;
        }
        let digits = j;
        while j < b.len()
            && if hex {
                b[j].is_ascii_hexdigit()
            } else {
                b[j].is_ascii_digit()
            }
        {
            j += 1;
        }
        let value = u32::from_str_radix(&text[digits..j], if hex { 16 } else { 10 });
        if let Ok(v) = value {
            if b.get(j) == Some(&b';') && char::from_u32(v).is_none() {
                return true;
            }
        }
        k = j;
    }
    false
}

/// A qualified name as expat reads it in namespace mode (ElementTree's parser): at most one
/// colon, neither first nor last. roxmltree takes `<:a/>` and `<a :b="1"/>`.
fn bad_qname(name: &str) -> bool {
    expat_refuses_name(name)
        || name.starts_with(':')
        || name.ends_with(':')
        || name.matches(':').count() > 1
}

/// A public identifier's character (`PubidChar`; `'` only inside double quotes).
fn is_pubid_char(c: u8, quote: u8) -> bool {
    c.is_ascii_alphanumeric()
        || b" \r\n-()+,./:=?;!*#@$_%".contains(&c)
        || (c == b'\'' && quote == b'"')
}

/// What roxmltree would read otherwise than expat, or could not survive, found by a byte scan
/// over tags, end tags, comments, CDATA sections, processing instructions and declarations
/// (exact for well-formed text; a malformed one roxmltree refuses anyway, so an earlier refusal
/// here keeps the code):
/// - elements nested deeper than [`MAX_DEPTH`]; otherwise the deepest nesting reached
///   (unclosed start tags count), which bounds roxmltree's recursion,
/// - a name (element, attribute, end tag, processing-instruction target, DOCTYPE) with a
///   non-ASCII character expat refuses, or with colons expat's namespace mode refuses (a
///   processing-instruction target takes none),
/// - `xmlns:p=""` (undeclaring a prefix) and `xmlns:xmlns`, which roxmltree accepts,
/// - a character outside `PubidChar` in the DOCTYPE's public identifier,
/// - a character reference expat refuses in character data or an attribute value;
///
/// and the element names with the prefix `xml` (see [`rebind_xml_prefix`]).
fn prescan(text: &str) -> Result<Scan, &'static str> {
    const INVALID: &str = "invalid XML";
    let b = text.as_bytes();
    let n = b.len();
    let after = |i: usize, pat: &[u8]| -> usize {
        b.get(i..)
            .and_then(|r| r.windows(pat.len()).position(|w| w == pat))
            .map_or(n, |p| i + p + pat.len())
    };
    let name_at = |i: usize| -> &str {
        let len = b
            .get(i..)
            .map_or(0, |r| r.iter().take_while(|&&c| is_name_byte(c)).count());
        &text[i..i + len]
    };
    let skip_spaces = |mut j: usize| {
        while j < n && is_xml_space(b[j]) {
            j += 1;
        }
        j
    };
    let refuse_if = |bad: bool| if bad { Err(INVALID) } else { Ok(()) };
    let pi_target = |j: usize| {
        let target = name_at(j);
        refuse_if(expat_refuses_name(target) || target.contains(':'))
    };
    let mut i = 0;
    let mut depth = 0usize;
    let mut scan = Scan::default();
    while i < n {
        let p = b[i..].iter().position(|&c| c == b'<').map_or(n, |p| i + p);
        refuse_if(bad_char_ref(&text[i..p]))?;
        if p >= n {
            break;
        }
        i = p;
        let rest = &b[i..];
        if rest.starts_with(b"</") {
            let name = name_at(i + 2);
            refuse_if(bad_qname(name))?;
            if name.starts_with("xml:") {
                scan.xml_prefixed.push((i + 2, None));
            }
            depth = depth.saturating_sub(1);
            i = after(i, b">");
        } else if rest.starts_with(b"<!--") {
            i = after(i + 4, b"-->");
        } else if rest.starts_with(b"<![CDATA[") {
            i = after(i + 9, b"]]>");
        } else if rest.starts_with(b"<?") {
            pi_target(i + 2)?;
            i = after(i + 2, b"?>");
        } else if rest.starts_with(b"<!") {
            if rest.starts_with(b"<!DOCTYPE") {
                let mut j = skip_spaces(i + 9);
                let name = name_at(j);
                refuse_if(bad_qname(name))?;
                j = skip_spaces(j + name.len());
                if b[j..].starts_with(b"PUBLIC") {
                    j = skip_spaces(j + 6);
                    if let Some(&q @ (b'"' | b'\'')) = b.get(j) {
                        let end = (after(j + 1, &[q]) - 1).max(j + 1);
                        refuse_if(b[j + 1..end].iter().any(|&c| !is_pubid_char(c, q)))?;
                    }
                }
            }
            // A declaration (the DOCTYPE with its internal subset): to its `>` outside
            // quotes, brackets, comments and processing instructions.
            let mut j = i + 2;
            let mut brackets = 0usize;
            while j < n {
                if b[j..].starts_with(b"<!--") {
                    j = after(j + 4, b"-->");
                    continue;
                }
                if b[j..].starts_with(b"<?") {
                    pi_target(j + 2)?;
                    j = after(j + 2, b"?>");
                    continue;
                }
                match b[j] {
                    q @ (b'"' | b'\'') => j = after(j + 1, &[q]) - 1,
                    b'[' => brackets += 1,
                    b']' => brackets = brackets.saturating_sub(1),
                    b'>' if brackets == 0 => break,
                    _ => {}
                }
                j += 1;
            }
            i = j + 1;
        } else {
            // A start tag: to its `>` outside quoted attribute values. Outside quotes it holds
            // only names (the element's, then the attributes'), spaces, `=` and `/`.
            let mut j = i + 1;
            let mut quote: Option<(u8, usize)> = None;
            let mut attribute: Option<&str> = None;
            let mut first = true;
            while j < n {
                match (quote, b[j]) {
                    (Some((q, from)), c) if c == q => {
                        let value = &text[from..j];
                        refuse_if(bad_char_ref(value))?;
                        if let Some(prefix) = attribute.and_then(|a| a.strip_prefix("xmlns:")) {
                            refuse_if(value.is_empty() || prefix == "xmlns")?;
                        }
                        quote = None;
                    }
                    (Some(_), _) => {}
                    (None, c @ (b'"' | b'\'')) => quote = Some((c, j + 1)),
                    (None, b'>') => break,
                    (None, c) if is_name_byte(c) => {
                        let name = name_at(j);
                        refuse_if(bad_qname(name))?;
                        if first && j == i + 1 && name.starts_with("xml:") {
                            scan.xml_prefixed.push((j, Some(name.len())));
                        }
                        attribute = (!first).then_some(name);
                        first = false;
                        j += name.len();
                        continue;
                    }
                    _ => {}
                }
                j += 1;
            }
            if j >= n || b[j - 1] != b'/' {
                depth += 1;
                if depth > MAX_DEPTH {
                    return Err(DEEP);
                }
                scan.depth = scan.depth.max(depth);
            }
            i = j + 1;
        }
    }
    Ok(scan)
}

/// What [`prescan`] found besides refusals.
#[derive(Debug, Default, PartialEq, Eq)]
struct Scan {
    /// The deepest element nesting reached (unclosed start tags count), which bounds
    /// roxmltree's recursion.
    depth: usize,
    /// Element names with the prefix `xml`, in text order: the name's offset, and the name's
    /// length for a start tag (`None` for an end tag).
    xml_prefixed: Vec<(usize, Option<usize>)>,
}

/// expat binds the prefix `xml` for elements too (ElementTree's tag `{XML namespace}name`,
/// the local name once namespaces are stripped); roxmltree binds it only for attributes and
/// refuses `<xml:a/>`. Such element names get a prefix absent from the text instead, declared
/// on each start tag that uses it; tags are local names here, so the namespace does not matter,
/// and start and end tags change alike, so a mismatch stays one.
fn rebind_xml_prefix(text: &str, names: &[(usize, Option<usize>)]) -> String {
    let mut prefix = "ariolos-xml".to_string();
    let mut k = 0;
    while text.contains(prefix.as_str()) {
        k += 1;
        prefix = format!("ariolos-xml{k}");
    }
    let declare = format!(" xmlns:{prefix}=\"urn:ariolos-import:xml\"");
    let mut out = String::with_capacity(text.len() + names.len() * declare.len());
    let mut at = 0;
    for &(pos, start) in names {
        out.push_str(&text[at..pos]);
        out.push_str(&prefix);
        // the name without its "xml"
        at = pos + 3;
        if let Some(len) = start {
            out.push_str(&text[at..pos + len]);
            out.push_str(&declare);
            at = pos + len;
        }
    }
    out.push_str(&text[at..]);
    out
}

/// The detail of a document nesting deeper than [`MAX_DEPTH`].
const DEEP: &str = "the XML nests too deeply";

fn invalid() -> ImportFailure {
    ImportFailure::new(FailureCode::BadFile, "invalid XML")
}

fn is_xml_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\r' | b'\n')
}

/// Whether the internal DTD subset declares an entity or an attribute list: expat would
/// expand the one and apply the defaults of the other, roxmltree reads neither alike. The scan
/// follows roxmltree's own prologue tokenizer, so it sees the declarations roxmltree accepts.
fn dtd_declares(text: &str) -> bool {
    let b = text.as_bytes();
    let starts = |i: usize, s: &[u8]| b.get(i..).is_some_and(|r| r.starts_with(s));
    let find = |i: usize, s: &[u8]| -> Option<usize> {
        b.get(i..)?
            .windows(s.len())
            .position(|w| w == s)
            .map(|p| i + p)
    };
    let skip_spaces = |mut i: usize| {
        while i < b.len() && is_xml_space(b[i]) {
            i += 1;
        }
        i
    };
    let mut i = 0;
    if starts(0, b"<?xml ") {
        match find(0, b"?>") {
            Some(j) => i = j + 2,
            None => return false,
        }
    }
    loop {
        i = skip_spaces(i);
        let end = if starts(i, b"<!--") {
            find(i + 4, b"-->").map(|j| j + 3)
        } else if starts(i, b"<?") {
            find(i + 2, b"?>").map(|j| j + 2)
        } else {
            break;
        };
        match end {
            Some(j) => i = j,
            None => return false,
        }
    }
    i = skip_spaces(i);
    if !starts(i, b"<!DOCTYPE") {
        return false;
    }
    i = skip_spaces(i + 9);
    while i < b.len() && !is_xml_space(b[i]) && b[i] != b'[' && b[i] != b'>' {
        i += 1;
    }
    i = skip_spaces(i);
    if starts(i, b"SYSTEM") || starts(i, b"PUBLIC") {
        let literals = if starts(i, b"PUBLIC") { 2 } else { 1 };
        i += 6;
        for _ in 0..literals {
            i = skip_spaces(i);
            let quote = match b.get(i) {
                Some(&q @ (b'"' | b'\'')) => q,
                _ => return false,
            };
            match find(i + 1, &[quote]) {
                Some(j) => i = j + 1,
                None => return false,
            }
        }
        i = skip_spaces(i);
    }
    if b.get(i) != Some(&b'[') {
        return false;
    }
    i += 1;
    loop {
        i = skip_spaces(i);
        if starts(i, b"<!ENTITY") || starts(i, b"<!ATTLIST") {
            return true;
        }
        let end = if starts(i, b"<!--") {
            find(i + 4, b"-->").map(|j| j + 3)
        } else if starts(i, b"<?") {
            find(i + 2, b"?>").map(|j| j + 2)
        } else if starts(i, b"<!ELEMENT") || starts(i, b"<!NOTATION") {
            find(i, b">").map(|j| j + 1)
        } else {
            // `]` ends the subset; anything else roxmltree refuses.
            return false;
        };
        match end {
            Some(j) => i = j,
            None => return false,
        }
    }
}

/// Parses decoded text: the pre-scan, entity and attribute-list declarations refused, parsed with
/// roxmltree (DTD allowed, never fetched) and copied into the tree. Any XML error: `bad_file`.
pub fn parse_xml(text: &str) -> Result<Doc, ImportFailure> {
    // `decode_xml` has taken the one byte order mark expat reads; roxmltree would skip a second.
    if text.starts_with('\u{feff}') {
        return Err(invalid());
    }
    let scan = prescan(text).map_err(|detail| ImportFailure::new(FailureCode::BadFile, detail))?;
    let depth = scan.depth;
    if dtd_declares(text) {
        return Err(ImportFailure::new(
            FailureCode::BadFile,
            "entity or attribute-list declarations are not allowed",
        ));
    }
    let mut text: Cow<str> = Cow::Borrowed(text);
    if !scan.xml_prefixed.is_empty() {
        text = Cow::Owned(rebind_xml_prefix(&text, &scan.xml_prefixed));
    }
    // expat takes any whitespace after `<?xml` as the declaration, roxmltree only a space (it
    // reads `<?xml\t...?>` as a processing instruction named xml, refused below).
    if text.starts_with("<?xml") && matches!(text.as_bytes().get(5), Some(b'\t' | b'\r' | b'\n')) {
        text = Cow::Owned(format!("<?xml {}", &text[6..]));
    }
    let parse = || {
        let opts = roxmltree::ParsingOptions {
            allow_dtd: true,
            ..roxmltree::ParsingOptions::default()
        };
        roxmltree::Document::parse_with_options(&text, opts).map_err(|_| invalid())
    };
    let rdoc = if depth <= INLINE_DEPTH {
        parse()?
    } else {
        // A deep document: roxmltree recurses once per level, so it runs on a thread with a
        // stack for the depth the pre-scan measured (`MAX_DEPTH` bounds it).
        let stack = (1 << 20) + (depth + INLINE_DEPTH) * STACK_PER_LEVEL;
        std::thread::scope(|scope| {
            let handle = std::thread::Builder::new()
                .name("ariolos-import-xml".into())
                .stack_size(stack)
                .spawn_scoped(scope, parse)
                .map_err(|_| ImportFailure::new(FailureCode::BadFile, DEEP))?;
            handle
                .join()
                .unwrap_or_else(|payload| std::panic::resume_unwind(payload))
        })?
    };
    build(&rdoc)
}

fn build(rdoc: &roxmltree::Document<'_>) -> Result<Doc, ImportFailure> {
    // Pass 1: every element in document order gets its arena slot.
    let mut slot: Vec<u32> = Vec::new();
    let mut nodes: Vec<Node> = Vec::new();
    for n in rdoc.root().descendants() {
        // expat reserves the PI target "xml" in any case for the declaration at the start.
        if n.is_pi()
            && n.pi()
                .is_some_and(|pi| pi.target.eq_ignore_ascii_case("xml"))
        {
            return Err(invalid());
        }
        if !n.is_element() {
            continue;
        }
        let idx = n.id().get_usize();
        if slot.len() <= idx {
            slot.resize(idx + 1, u32::MAX);
        }
        slot[idx] = u32::try_from(nodes.len()).map_err(|_| invalid())?;
        let attrib = n
            .attributes()
            .map(|a| {
                let key = match a.namespace() {
                    Some(ns) => format!("{{{ns}}}{}", a.name()),
                    None => a.name().to_string(),
                };
                (key, a.value().to_string())
            })
            .collect();
        nodes.push(Node {
            tag: n.tag_name().name().to_string(),
            attrib,
            text: None,
            tail: None,
            children: Vec::new(),
        });
    }
    let root = rdoc.root_element();
    // Pass 2: children, text and tails (character data joined across comments and PIs).
    for n in rdoc.root().descendants().filter(|n| n.is_element()) {
        let me = slot[n.id().get_usize()] as usize;
        let mut pending = String::new();
        let mut last: Option<usize> = None;
        let mut children = Vec::new();
        for ch in n.children() {
            if ch.is_text() {
                pending.push_str(ch.text().unwrap_or(""));
            } else if ch.is_element() {
                let c = slot[ch.id().get_usize()] as usize;
                flush(&mut nodes, me, last, &mut pending);
                children.push(ElId(c as u32));
                last = Some(c);
            }
        }
        flush(&mut nodes, me, last, &mut pending);
        nodes[me].children = children;
    }
    Ok(Doc {
        nodes,
        root: ElId(slot[root.id().get_usize()]),
    })
}

fn flush(nodes: &mut [Node], parent: usize, last: Option<usize>, pending: &mut String) {
    if pending.is_empty() {
        return;
    }
    let data = std::mem::take(pending);
    let target = match last {
        Some(c) => &mut nodes[c].tail,
        None => &mut nodes[parent].text,
    };
    match target {
        Some(t) => t.push_str(&data),
        None => *target = Some(data),
    }
}

/// A timewise score as partwise: a `score-partwise` root holding the root's non-measure children
/// and one `part` per part id with the measures' contents.
pub fn timewise_to_partwise(doc: &mut Doc) {
    let old = doc.root;
    let attrib = doc.node(old).attrib.clone();
    let out = doc.new_element("score-partwise", attrib);
    let children = doc.node(old).children.clone();
    for &ch in &children {
        if doc.node(ch).tag != "measure" {
            doc.append(out, ch);
        }
    }
    // pid -> part (appended to `out` in first-seen order); a part without id gets a part
    // without id.
    let mut parts: HashMap<Option<String>, ElId> = HashMap::new();
    for &meas in &children {
        if doc.node(meas).tag != "measure" {
            continue;
        }
        let measure_attrib = doc.node(meas).attrib.clone();
        let part_ids: Vec<ElId> = doc
            .node(meas)
            .children
            .iter()
            .copied()
            .filter(|&p| doc.node(p).tag == "part")
            .collect();
        for p in part_ids {
            let pid = doc.el(p).get("id").map(str::to_string);
            let part = match parts.get(&pid) {
                Some(&el) => el,
                None => {
                    let attrib = pid
                        .iter()
                        .map(|id| ("id".to_string(), id.clone()))
                        .collect();
                    let el = doc.new_element("part", attrib);
                    doc.append(out, el);
                    parts.insert(pid, el);
                    el
                }
            };
            let m = doc.new_element("measure", measure_attrib.clone());
            doc.append(part, m);
            let contents = doc.node(p).children.clone();
            for c in contents {
                doc.append(m, c);
            }
        }
    }
    doc.root = out;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> Doc {
        parse_xml(s).expect("parses")
    }

    #[test]
    fn text_and_tail_like_elementtree() {
        let d = parse("<a>x<!--c-->y<?pi z?>w<b/>z<!--c-->q<c/></a>");
        let a = d.el(d.root());
        assert_eq!(a.text(), Some("xyw"));
        assert_eq!(a.child(0).unwrap().tail(), Some("zq"));
        assert_eq!(a.child(1).unwrap().tail(), None);
        let d = parse("<a><![CDATA[]]></a>");
        assert_eq!(d.el(d.root()).text(), None);
        let d = parse("<a><!--x--></a>");
        assert_eq!(d.el(d.root()).text(), None);
        let d = parse("<a>1<![CDATA[<2>]]>&amp;3</a>");
        assert_eq!(d.el(d.root()).text(), Some("1<2>&3"));
    }

    #[test]
    fn attributes_and_namespaces() {
        let d = parse("<a>&#10;<b x='1&#10;2\t3\n4'/></a>");
        let a = d.el(d.root());
        assert_eq!(a.child(0).unwrap().get("x"), Some("1\n2 3 4"));
        assert_eq!(a.text(), Some("\n"));
        let d = parse("<s:a xmlns:s='u' xmlns:x='v' x:y='1' xml:lang='de' z='2'><s:b/></s:a>");
        let a = d.el(d.root());
        assert_eq!(a.tag(), "a");
        assert_eq!(a.child(0).unwrap().tag(), "b");
        assert_eq!(a.get("{v}y"), Some("1"));
        assert_eq!(
            a.get("{http://www.w3.org/XML/1998/namespace}lang"),
            Some("de")
        );
        assert_eq!(a.get("z"), Some("2"));
        assert_eq!(a.get("y"), None);
        assert_eq!(local("{u}tag"), "tag");
        assert_eq!(local("tag"), "tag");
    }

    #[test]
    fn lookups() {
        let d = parse("<r><a>1</a><b/><a>2</a><c><a>3</a></c></r>");
        let r = d.el(d.root());
        assert_eq!(r.len(), 4);
        assert_eq!(r.find("a").unwrap().text(), Some("1"));
        assert_eq!(
            r.findall("a")
                .map(|e| e.text().unwrap())
                .collect::<Vec<_>>(),
            ["1", "2"]
        );
        assert_eq!(r.findtext("b"), Some(""));
        assert_eq!(r.findtext("x"), None);
        let tags: Vec<&str> = r.iter().map(|e| e.tag()).collect();
        assert_eq!(tags, ["r", "a", "b", "a", "c", "a"]);
    }

    #[test]
    fn nesting_depth_is_bounded() {
        let nest = |depth: usize| format!("{}{}", "<a x='>/'>".repeat(depth), "</a>".repeat(depth));
        let depth = |text: &str| prescan(text).map(|s| s.depth);
        assert_eq!(depth(&nest(INLINE_DEPTH)), Ok(INLINE_DEPTH));
        let d = parse(&nest(INLINE_DEPTH));
        assert_eq!(d.el(d.root()).iter().count(), INLINE_DEPTH);
        assert_eq!(
            parse_xml(&nest(MAX_DEPTH + 1)).unwrap_err().detail,
            "the XML nests too deeply"
        );
        // Siblings, empty elements, comments and CDATA do not nest.
        let flat = format!(
            "<!DOCTYPE a [<!-- ' [ --><!ELEMENT a ANY>]><a>{}</a>",
            "<b/><c><!--<d>--><![CDATA[<e>]]></c><?p <f>?>".repeat(5000)
        );
        assert_eq!(depth(&flat), Ok(2));
        assert!(parse_xml(&flat).is_ok());
        // Unclosed start tags count even when the file breaks off.
        assert_eq!(depth(&"<a>".repeat(MAX_DEPTH)), Ok(MAX_DEPTH));
        assert!(prescan(&"<a>".repeat(MAX_DEPTH + 1)).is_err());
    }

    #[test]
    fn deep_nesting_parses_as_expat_reads_it() {
        // roxmltree's recursion needs more stack than a test thread (2 MiB) has from about 120
        // levels on.
        let depth = 3000;
        let text = format!(
            "<r><i>{}deep{}</i><b/></r>",
            "<x>".repeat(depth),
            "</x>".repeat(depth)
        );
        let d = parse(&text);
        let r = d.el(d.root());
        assert_eq!(r.iter().count(), depth + 3);
        let deepest = r.iter().last().unwrap();
        assert_eq!((deepest.tag(), deepest.text()), ("b", None));
        let x = r.find("i").unwrap().iter().nth(depth).unwrap();
        assert_eq!((x.tag(), x.text(), x.len()), ("x", Some("deep"), 0));
        // A malformed deep document is refused, not a crash.
        assert!(parse_xml(&format!("<r>{}", "<x>".repeat(depth))).is_err());
    }

    #[test]
    fn refuses_what_expat_refuses_or_reads_otherwise() {
        assert!(parse_xml("<a><?xml x?></a>").is_err());
        assert!(parse_xml("<a><?XML x?></a>").is_err());
        assert!(parse_xml("<a").is_err());
        assert!(parse_xml("").is_err());
        assert!(parse_xml("<a>&nbsp;</a>").is_err());
        assert!(parse_xml("<!DOCTYPE a [<!ATTLIST a x CDATA 'd'>]><a/>").is_err());
        assert!(parse_xml("<!DOCTYPE a [<!-- c --><!ENTITY e 'x'>]><a/>").is_err());
        assert!(parse_xml(
            "<!DOCTYPE a SYSTEM \"a.dtd\" [<!ELEMENT a ANY><!ATTLIST a x CDATA 'd'>]><a/>"
        )
        .is_err());
        // Accepted as expat does.
        assert!(parse_xml("<?xml\tversion='1.0'?><a/>").is_ok());
        assert!(parse_xml("<?xmlfoo x?><a/>").is_ok());
        assert!(parse_xml("<a b='\u{feff}'>&#xFEFF;</a>").is_ok());
        assert!(parse_xml(
            "<!DOCTYPE score-partwise PUBLIC \"-//Recordare//DTD MusicXML 4.0 Partwise//EN\" \"http://www.musicxml.org/dtds/partwise.dtd\"><score-partwise/>"
        )
        .is_ok());
        assert!(parse_xml("<!DOCTYPE a [<!ELEMENT a ANY>]><a><!-- <!ATTLIST --></a>").is_ok());
        // `decode_xml` took the byte order mark; a second one is character data before the root.
        assert!(parse_xml("\u{feff}<a/>").is_err());
    }

    #[test]
    fn element_names_with_the_xml_prefix_as_expat_reads_them() {
        // expat binds `xml` on elements too (ElementTree tag `{XML namespace}a`, local `a`);
        // roxmltree refuses such elements unless the prefix is rebound first.
        // (tag, attributes, tail) of every element in document order
        let elements = |text: &str| -> Vec<Node> {
            let d = parse(text);
            let all: Vec<Node> = d.el(d.root()).iter().map(|e| e.node().clone()).collect();
            all
        };
        let node =
            |tag: &str, attrib: &[(&str, &str)], text: Option<&str>, tail: Option<&str>| Node {
                tag: tag.into(),
                attrib: attrib.iter().map(|&(k, v)| (k.into(), v.into())).collect(),
                text: text.map(Into::into),
                tail: tail.map(Into::into),
                children: Vec::new(),
            };
        let mut a = elements("<xml:a/>");
        assert_eq!(a, [node("a", &[], None, None)]);
        a = elements("<r ariolos-xml='1'><xml:a b='1'>t</xml:a>u<xml:b/></r>");
        for n in &mut a {
            n.children.clear();
        }
        assert_eq!(
            a,
            [
                node("r", &[("ariolos-xml", "1")], None, None),
                node("a", &[("b", "1")], Some("t"), Some("u")),
                node("b", &[], None, None),
            ]
        );
        for ok in [
            "<r xmlns='u'><xml:a/></r>",
            "<r xmlns:xml='http://www.w3.org/XML/1998/namespace'><xml:a/></r>",
            "<r><xml:a xmlns:xml='http://www.w3.org/XML/1998/namespace'/></r>",
        ] {
            let tags: Vec<String> = elements(ok).into_iter().map(|n| n.tag).collect();
            assert_eq!(tags, ["r", "a"], "{ok}");
        }
        for bad in [
            "<xml:a></a>",
            "<a></xml:a>",
            "<xml:a></xml:b>",
            "<r><xml:a xmlns:xml='v'/></r>",
            "<xml:a:b/>",
            "<xmlns:a/>",
            "<r><xml:/></r>",
        ] {
            assert!(parse_xml(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn names_and_character_references_as_expat_reads_them() {
        // Non-ASCII name characters: expat's fourth-edition tables, wherever a name stands.
        assert!(parse_xml("<\u{e9}t\u{e9} \u{e0}=\"1\"><a\u{b7}\u{300}/></\u{e9}t\u{e9}>").is_ok());
        assert!(parse_xml("<a><?p\u{e9} x?><\u{4e00}/></a>").is_ok());
        for bad in [
            "<a\u{e3f}/>",
            "<a><\u{2070}a/></a>",
            "<a><b\u{1f600}/></a>",
            "<a \u{b7}x=\"1\"/>",
            "<a x\u{d7}=\"1\"/>",
            "<a><?p\u{2070} x?></a>",
            "<!DOCTYPE a\u{2070}><a/>",
            "<!DOCTYPE a [<?p\u{2070} x?>]><a/>",
        ] {
            assert!(parse_xml(bad).is_err(), "{bad:?}");
        }
        assert!(!expat_refuses_name("\u{e9}t\u{e9}"));
        assert!(expat_refuses_name("\u{300}a"));
        assert!(!expat_refuses_name("a\u{300}"));
        // Character references to surrogates or beyond U+10FFFF (roxmltree: U+FFFD).
        let d =
            parse("<a b='&#x41;&#66;'>&#x1F600;&#00065;<![CDATA[&#xD800;]]><!-- &#xD800; --></a>");
        let a = d.el(d.root());
        assert_eq!(a.get("b"), Some("AB"));
        assert_eq!(a.text(), Some("\u{1f600}A&#xD800;"));
        for bad in [
            "<a>&#xD800;</a>",
            "<a>&#55296;</a>",
            "<a>x&#x110000;</a>",
            "<a b=\"&#xDFFF;\"/>",
            "<a b='&#xFFFFFFFF;'/>",
            "<a><b/>&#1114112;</a>",
        ] {
            assert!(parse_xml(bad).is_err(), "{bad:?}");
        }
        assert!(!bad_char_ref("&#xD800 &#X41; &#x;"));
        // Namespace mode: qualified names, no colon in a processing-instruction target.
        assert!(parse_xml("<a xmlns:p='u' p:b='1'><p:c/><?p-q x?></a>").is_ok());
        for bad in [
            "<:a/>",
            "<a :b='1'/>",
            "<a><?p:q x?></a>",
            "<!DOCTYPE :a><a/>",
            "<!DOCTYPE a:b:c><a/>",
            "<a xmlns:p=''/>",
            "<a xmlns:xmlns='u'/>",
        ] {
            assert!(parse_xml(bad).is_err(), "{bad:?}");
        }
        assert!(parse_xml("<!DOCTYPE a:b><a/>").is_ok());
        assert!(parse_xml("<a xmlns=''/>").is_ok());
        // Public identifiers.
        assert!(
            parse_xml("<!DOCTYPE a PUBLIC \"-//R'x//EN \r\n()+,./:=?;!*#@$_%\" 'y'><a/>").is_ok()
        );
        for bad in [
            "<!DOCTYPE a PUBLIC \"a\tb\" 'y'><a/>",
            "<!DOCTYPE a PUBLIC 'a\"b' 'y'><a/>",
            "<!DOCTYPE a PUBLIC '\u{e9}' 'y'><a/>",
            "<!DOCTYPE a PUBLIC '",
        ] {
            assert!(parse_xml(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn timewise_becomes_partwise() {
        let mut d = parse(
            "<score-timewise version='4.0'><part-list/><measure number='1'><part id='P1'><note/></part>\
             <part id='P2'><rest/></part></measure><measure number='2'><part id='P1'><note/><note/></part></measure></score-timewise>",
        );
        timewise_to_partwise(&mut d);
        let r = d.el(d.root());
        assert_eq!(r.tag(), "score-partwise");
        assert_eq!(r.get("version"), Some("4.0"));
        let kids: Vec<&str> = r.children().map(|c| c.tag()).collect();
        assert_eq!(kids, ["part-list", "part", "part"]);
        let p1 = r.child(1).unwrap();
        assert_eq!(p1.get("id"), Some("P1"));
        let ms: Vec<(Option<&str>, usize)> =
            p1.children().map(|m| (m.get("number"), m.len())).collect();
        assert_eq!(ms, [(Some("1"), 1), (Some("2"), 2)]);
        assert_eq!(
            r.child(2)
                .unwrap()
                .child(0)
                .unwrap()
                .child(0)
                .unwrap()
                .tag(),
            "rest"
        );
    }
}
