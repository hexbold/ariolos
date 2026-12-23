//! A small XML element tree and pretty printer (two-space indentation, escaped text).

#[derive(Debug, Clone)]
pub struct El {
    pub name: &'static str,
    pub attrs: Vec<(&'static str, String)>,
    pub text: Option<String>,
    pub children: Vec<El>,
}

impl El {
    pub fn new(name: &'static str) -> El {
        El {
            name,
            attrs: Vec::new(),
            text: None,
            children: Vec::new(),
        }
    }

    pub fn text(name: &'static str, text: impl Into<String>) -> El {
        let mut el = El::new(name);
        el.text = Some(text.into());
        el
    }

    pub fn attr(mut self, name: &'static str, value: impl Into<String>) -> El {
        self.attrs.push((name, value.into()));
        self
    }

    pub fn child(mut self, child: El) -> El {
        self.children.push(child);
        self
    }

    pub fn push(&mut self, child: El) {
        self.children.push(child);
    }

    pub fn set_attr(&mut self, name: &'static str, value: impl Into<String>) {
        self.attrs.push((name, value.into()));
    }

    fn write(&self, out: &mut String, depth: usize) {
        for _ in 0..depth {
            out.push_str("  ");
        }
        out.push('<');
        out.push_str(self.name);
        for (k, v) in &self.attrs {
            out.push(' ');
            out.push_str(k);
            out.push_str("=\"");
            escape(v, true, out);
            out.push('"');
        }
        if self.children.is_empty() {
            match &self.text {
                Some(t) => {
                    out.push('>');
                    escape(t, false, out);
                    out.push_str("</");
                    out.push_str(self.name);
                    out.push_str(">\n");
                }
                None => out.push_str("/>\n"),
            }
            return;
        }
        out.push_str(">\n");
        for c in &self.children {
            c.write(out, depth + 1);
        }
        for _ in 0..depth {
            out.push_str("  ");
        }
        out.push_str("</");
        out.push_str(self.name);
        out.push_str(">\n");
    }
}

fn escape(text: &str, attr: bool, out: &mut String) {
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attr => out.push_str("&quot;"),
            // Characters XML 1.0 cannot carry are dropped.
            '\t' | '\n' | '\r' => out.push(ch),
            c if (c as u32) < 0x20 || c == '\u{FFFE}' || c == '\u{FFFF}' => {}
            c => out.push(c),
        }
    }
}

/// Serializes a MusicXML 4.0 partwise document.
pub fn document(root: &El) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?>\n<!DOCTYPE score-partwise PUBLIC \"-//Recordare//DTD MusicXML 4.0 Partwise//EN\" \"http://www.musicxml.org/dtds/partwise.dtd\">\n",
    );
    root.write(&mut out, 0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_and_indents() {
        let el = El::new("a")
            .attr("x", "1 \"&\" <")
            .child(El::text("b", "x < y & z"))
            .child(El::new("c"));
        let mut out = String::new();
        el.write(&mut out, 0);
        assert_eq!(
            out,
            "<a x=\"1 &quot;&amp;&quot; &lt;\">\n  <b>x &lt; y &amp; z</b>\n  <c/>\n</a>\n"
        );
    }
}
