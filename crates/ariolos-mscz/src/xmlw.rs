//! A small indenting XML writer for the .mscx and the style file.

pub struct W {
    out: String,
    stack: Vec<&'static str>,
}

/// Text content and attribute values escaped for XML; characters XML 1.0 forbids are dropped.
pub fn escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\t' | '\n' | '\r' => o.push(c),
            c if (c as u32) < 0x20 => {}
            c => o.push(c),
        }
    }
    o
}

impl W {
    pub fn new() -> W {
        W {
            out: String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"),
            stack: Vec::new(),
        }
    }

    fn indent(&mut self) {
        for _ in 0..self.stack.len() {
            self.out.push_str("  ");
        }
    }

    fn attrs(&mut self, attrs: &[(&str, &str)]) {
        for (k, v) in attrs {
            self.out.push(' ');
            self.out.push_str(k);
            self.out.push_str("=\"");
            self.out.push_str(&escape(v));
            self.out.push('"');
        }
    }

    pub fn open(&mut self, tag: &'static str) {
        self.open_with(tag, &[]);
    }

    pub fn open_with(&mut self, tag: &'static str, attrs: &[(&str, &str)]) {
        self.indent();
        self.out.push('<');
        self.out.push_str(tag);
        self.attrs(attrs);
        self.out.push_str(">\n");
        self.stack.push(tag);
    }

    pub fn close(&mut self) {
        let tag = self.stack.pop().expect("balanced writer");
        self.indent();
        self.out.push_str("</");
        self.out.push_str(tag);
        self.out.push_str(">\n");
    }

    /// `<tag>text</tag>` with escaped text.
    pub fn text(&mut self, tag: &str, text: &str) {
        self.raw_text(tag, &escape(text));
    }

    /// `<tag>markup</tag>` with markup the caller escaped (MuseScore's rich text).
    pub fn raw_text(&mut self, tag: &str, markup: &str) {
        self.indent();
        self.out.push('<');
        self.out.push_str(tag);
        self.out.push('>');
        self.out.push_str(markup);
        self.out.push_str("</");
        self.out.push_str(tag);
        self.out.push_str(">\n");
    }

    /// `<tag a="v">text</tag>` with escaped text.
    pub fn text_with(&mut self, tag: &str, attrs: &[(&str, &str)], text: &str) {
        self.raw_text_with(tag, attrs, &escape(text));
    }

    pub fn raw_text_with(&mut self, tag: &str, attrs: &[(&str, &str)], markup: &str) {
        self.indent();
        self.out.push('<');
        self.out.push_str(tag);
        self.attrs(attrs);
        self.out.push('>');
        self.out.push_str(markup);
        self.out.push_str("</");
        self.out.push_str(tag);
        self.out.push_str(">\n");
    }

    pub fn num(&mut self, tag: &str, n: impl std::fmt::Display) {
        self.raw_text(tag, &n.to_string());
    }

    /// `<tag a="v"/>`.
    pub fn empty(&mut self, tag: &str, attrs: &[(&str, &str)]) {
        self.indent();
        self.out.push('<');
        self.out.push_str(tag);
        self.attrs(attrs);
        self.out.push_str("/>\n");
    }

    pub fn finish(self) -> String {
        assert!(self.stack.is_empty(), "balanced writer");
        self.out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_nested_escaped_elements() {
        let mut w = W::new();
        w.open_with("museScore", &[("version", "4.60")]);
        w.text("text", "a < b & \"c\"\u{1}");
        w.empty("program", &[("value", "0")]);
        w.close();
        assert_eq!(
            w.finish(),
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<museScore version=\"4.60\">\n  \
             <text>a &lt; b &amp; &quot;c&quot;</text>\n  <program value=\"0\"/>\n</museScore>\n"
        );
    }
}
