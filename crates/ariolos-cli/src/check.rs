//! `ariolos score check --ly`: whether LilyPond source on stdin is strict Ariolos notation.
//! The verdict is the strict gate's (`ariolos_lyimport::strict::check_source`: the source
//! guard, the strict checks and the engraver front), never LilyPond's:
//! `{"parsed", "errors": [...], "warnings": [...], "engravable"}`, each issue `{"code", "line",
//! "at", "what", "message"}` with the gate's fixed code and its fix (`report::message`). A text
//! the parser refuses is one error `unsupported:<category>`. A panic of the gate exits 3 with
//! `check_failed`, which is a failed check and never a verdict.

use std::panic::{catch_unwind, AssertUnwindSafe};

use ariolos_lyimport::explain::refusal;
use ariolos_lyimport::report::{message, Issue};
use ariolos_lyimport::strict::{check_source, Verdict};
use serde_json::{json, Value};

/// The exit code and stderr token of a panic in the gate.
pub const FAILED: (u8, &str) = (3, "check_failed");

/// The verdict on `source`, or `None` when the gate panicked.
pub fn verdict(source: &str) -> Option<Value> {
    let checked = catch_unwind(AssertUnwindSafe(|| check_source(source))).ok()?;
    Some(match checked {
        Ok(verdict) => verdict_json(&verdict),
        Err(refused) => {
            let error = issue(&refusal(source, &refused));
            json!({"parsed": false, "errors": [error], "warnings": [], "engravable": false})
        }
    })
}

fn verdict_json(verdict: &Verdict) -> Value {
    let issues = |list: &[Issue]| -> Vec<Value> { list.iter().map(issue).collect() };
    json!({"parsed": true, "errors": issues(&verdict.errors),
        "warnings": issues(&verdict.warnings), "engravable": verdict.engravable})
}

fn issue(issue: &Issue) -> Value {
    json!({"code": issue.code, "line": issue.line, "at": issue.at, "what": issue.what,
        "message": message(issue)})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn score(bar: &str) -> String {
        format!(
            "\\version \"2.26.0\"\n\\language \"english\"\n\n\\header {{ title = \"T\" tagline = ##f }}\n\n\
             mel.1 = {{ {bar} }}\n\nmelody = {{ \\clef treble \\key c \\major \\time 4/4 \\mel.1 | \\bar \"|.\" }}\n\n\
             \\score {{\n  \\new Staff \\with {{ instrumentName = \"Flute\" shortInstrumentName = \"Fl.\" midiInstrument = \"flute\" }} \\melody\n  \\layout {{}}\n  \\midi {{}}\n}}\n"
        )
    }

    #[test]
    fn a_strict_score_passes_and_a_seeded_refusal_names_its_code_line_and_fix() {
        let pass = verdict(&score("c''4 d''4 e''4 f''4")).unwrap();
        assert_eq!(
            pass,
            json!({"parsed": true, "errors": [], "warnings": [], "engravable": true})
        );
        let short = verdict(&score("c''4 d''4 e''4")).unwrap();
        let errors = short["errors"].as_array().unwrap();
        assert_eq!(errors[0]["code"], "L1.bar_length", "{short}");
        assert_eq!(errors[0]["line"], 6);
        assert_eq!(errors[0]["at"], "mel.1");
        assert!(errors[0]["message"].as_str().is_some_and(|m| !m.is_empty()));
        assert_eq!(short["engravable"], false);
        let scheme = verdict(&score("c''4 d''4 e''4 f''4 #(display 1)")).unwrap();
        assert_eq!(scheme["errors"][0]["code"], "scheme", "{scheme}");
    }

    #[test]
    fn a_text_the_parser_refuses_is_one_error_with_its_category() {
        let refused = verdict("\\version \"2.26.0\"\n\\language \"klingon\"\n").unwrap();
        assert_eq!(refused["parsed"], false);
        assert_eq!(refused["errors"][0]["code"], "unsupported:language");
        let text = refused["errors"][0]["message"].as_str().unwrap();
        assert!(text.contains("\\language \"english\""), "{text}");
    }
}
