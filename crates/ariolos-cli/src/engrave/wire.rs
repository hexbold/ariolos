//! The identity of an engraving reply: the engraver's version with [`SVG_REVISION`] appended,
//! so a caller can key cached pages by it.
use std::io::{self, Write};

pub(super) const SVG_REVISION: &str = ".cursor1";

pub(super) fn write_reply(out: &mut impl Write, text: &str, layout: &str) -> io::Result<()> {
    // app::reply serializes compact JSON in key order: only its typed display echo
    // can precede this top-level field. Its strings (including names) are escaped.
    // Locate the identity before the pages and write their original bytes directly.
    let field = format!(r#""engraver":"{layout}""#);
    let index = text.find(&field).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "missing engraving reply identity",
        )
    })? + field.len()
        - 1;
    out.write_all(&text.as_bytes()[..index])?;
    out.write_all(SVG_REVISION.as_bytes())?;
    out.write_all(&text.as_bytes()[index..])?;
    out.write_all(b"\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn revises_only_the_identity_for_default_and_display_replies() {
        let layout = "0.1.0+layout.12";
        for prefix in [
            "",
            r#""display":{"combined":[{"name":"\"engraver\":\"0.1.0+layout.12\""}]},"#,
        ] {
            let body = format!(
                r#"{{{prefix}"engraver":"{layout}","font":"bravura","pages":[{{"svg":"<svg/>"}}]}}"#
            );
            let mut output = Vec::new();
            write_reply(&mut output, &body, layout).unwrap();
            assert_eq!(String::from_utf8(output).unwrap(), format!(
                "{{{prefix}\"engraver\":\"{layout}.cursor1\",\"font\":\"bravura\",\"pages\":[{{\"svg\":\"<svg/>\"}}]}}\n"
            ));
        }
    }
}
