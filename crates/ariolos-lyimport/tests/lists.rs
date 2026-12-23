//! The strict gate's closed lists (`strict.rs`) against the Ariolos engraver's tables: each list
//! the gate accepts names from equals what the engraver's front draws, so a name the engraver
//! learns to draw fails here until the gate lists it too.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ariolos_lyimport::strict::{
    self, BAR_COMMANDS, CLEF_SPELLINGS, ENGRAVED_CLEFS, GLYPH_ONLY_DYNAMICS, LAYOUT_COMMANDS,
    V1_ARTICULATIONS, V1_DYNAMICS, V1_MODES, V1_POST_COMMANDS,
};
use ariolos_score::model::{Bar, Item, Post};

fn set<'a>(lists: &[&[&'a str]]) -> BTreeSet<&'a str> {
    lists.iter().flat_map(|l| l.iter().copied()).collect()
}

fn sorted_and_unique(list: &[&str]) -> bool {
    list.windows(2).all(|w| w[0] < w[1])
}

/// A strict piece of one bar, `bar` in 4/4 on a flute staff.
fn piece(bar: &str) -> String {
    format!(
        "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ title = \"L\" tagline = ##f }}\n\
         mel.1 = {{ {bar} }}\n\
         mel = {{ \\clef treble \\key c \\major \\time 4/4 \\mel.1 | \\bar \"|.\" }}\n\
         \\score {{ \\new Staff \\with {{ midiInstrument = \"flute\" }} \\mel \\layout {{}} \\midi {{}} }}\n"
    )
}

/// The post-events of the first note of `bar`, as the parser reads them.
fn first_posts(bar: &str) -> Vec<Post> {
    let Ok(parsed) = ariolos_score::parse_detailed(&piece(bar)) else {
        return Vec::new();
    };
    let Some(Bar::Structured(b)) = parsed.score.measures[0].bars.get("mel") else {
        return Vec::new();
    };
    b.items
        .iter()
        .find_map(|i| match i {
            Item::Note(n) => n.post.clone(),
            _ => None,
        })
        .unwrap_or_default()
}

#[test]
fn the_lists_are_sorted_and_unique() {
    for list in [
        ENGRAVED_CLEFS,
        CLEF_SPELLINGS,
        V1_MODES,
        V1_DYNAMICS,
        GLYPH_ONLY_DYNAMICS,
        V1_ARTICULATIONS,
        V1_POST_COMMANDS,
        LAYOUT_COMMANDS,
        BAR_COMMANDS,
    ] {
        assert!(sorted_and_unique(list), "{list:?}");
    }
}

#[test]
fn scripts_are_the_engravers() {
    assert_eq!(
        set(&[V1_ARTICULATIONS]),
        set(&[ariolos_engrave::script_names()])
    );
}

#[test]
fn dynamics_are_the_engravers_that_lilypond_defines() {
    assert_eq!(
        set(&[V1_DYNAMICS, GLYPH_ONLY_DYNAMICS]),
        set(&[ariolos_engrave::dynamic_names()])
    );
    assert!(set(&[V1_DYNAMICS]).is_disjoint(&set(&[GLYPH_ONLY_DYNAMICS])));
    let read = |name: &str| {
        first_posts(&format!("c''1\\{name}"))
            .iter()
            .any(|p| matches!(p, Post::Dynamic { value, .. } if value == name))
    };
    for name in V1_DYNAMICS {
        assert!(read(name), "\\{name} is not read as a dynamic");
    }
    for name in GLYPH_ONLY_DYNAMICS {
        assert!(!read(name), "\\{name} is read as a dynamic");
    }
    // LilyPond's dynamics with no SMuFL glyph of their own are drawn letter by letter.
    for name in ["sp", "spp", "sff"] {
        assert!(V1_DYNAMICS.contains(&name), "\\{name}");
    }
}

#[test]
fn clefs_are_the_engravers_without_the_other_spellings() {
    assert_eq!(
        set(&[ENGRAVED_CLEFS, CLEF_SPELLINGS]),
        set(&[ariolos_engrave::clef_names()])
    );
    assert!(set(&[ENGRAVED_CLEFS]).is_disjoint(&set(&[CLEF_SPELLINGS])));
}

#[test]
fn modes_are_the_engravers() {
    assert_eq!(set(&[V1_MODES]), set(&[ariolos_engrave::mode_names()]));
}

#[test]
fn layout_commands_are_the_engravers() {
    assert_eq!(
        set(&[LAYOUT_COMMANDS]),
        set(&[ariolos_engrave::layout_names()])
    );
}

/// The front has no table of post commands: each one, written on a note, must become a mark
/// without an error or a warning, and a command outside the list must not.
#[test]
fn post_commands_are_drawn_by_the_front() {
    for name in V1_POST_COMMANDS {
        let bar = match *name {
            "glissando" => r"c''2\glissando d''2".to_string(),
            "startTrillSpan" | "stopTrillSpan" => {
                r"c''2\startTrillSpan d''2\stopTrillSpan".to_string()
            }
            _ => format!("c''1\\{name}"),
        };
        let (_, warnings) = ariolos_engrave::front::build(&piece(&bar))
            .unwrap_or_else(|e| panic!("\\{name}: {} {}", e.code, e.message));
        assert!(
            warnings.is_empty(),
            "\\{name}: {:?}",
            warnings.first().map(|w| w.code)
        );
    }
    assert!(ariolos_engrave::front::build(&piece("c''1\\harmonic")).is_err());
}

/// Every bar command, written where strict notation writes it, passes the gate and engraves.
#[test]
fn bar_commands_pass_the_gate_and_engrave() {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lists/bar-commands.ly");
    let text = std::fs::read_to_string(&path).unwrap();
    for word in BAR_COMMANDS {
        assert!(
            text.contains(&format!("\\{word} ")),
            "the fixture does not write \\{word}"
        );
    }
    let v = strict::check_source(&text).unwrap();
    assert_eq!((&v.errors, &v.warnings), (&vec![], &vec![]));
    assert!(v.engravable);
    let (_, warnings) =
        ariolos_engrave::engrave(&text, &ariolos_engrave::layout::Options::default()).unwrap();
    assert!(
        warnings.is_empty(),
        "{:?}",
        warnings.first().map(|w| w.code)
    );
}

#[test]
fn layout_controls_are_rejected_on_write_and_reported_on_import() {
    for name in LAYOUT_COMMANDS {
        let text = piece(&format!(r"c''2 \{name} d''2"));
        let v = strict::check_source(&text).unwrap();
        assert!(!v.engravable, "{name}");
        let code = match *name {
            "pageBreak" | "noPageBreak" | "noBreak" => "file.forbidden",
            _ => "layout.lilypond",
        };
        assert!(
            v.errors.iter().any(|e| e.code == code),
            "{name}: {:?}",
            v.errors
        );
        let converted = ariolos_lyimport::import_ly(&text, &Default::default())
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert!(converted.engravable, "{name}");
        assert!(!converted.text.contains(&format!(r"\{name}")), "{name}");
        assert!(
            converted
                .report
                .iter()
                .any(|r| r.code == "ly.layout_removed"),
            "{name}"
        );
    }
}

/// Every script name of the lexer (`ariolos-lex/words/articulations.txt`) is either drawn by the
/// front, from a row of its script table, or refused by the gate and the front alike.
#[test]
fn every_script_name_is_drawn_or_refused() {
    let list = include_str!("../../ariolos-lex/words/articulations.txt");
    let names: Vec<&str> = list
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    assert!(names.len() > 50, "{}", names.len());
    for name in names {
        // The one spelling strict notation writes: `->` for `\\accent`, `\\fermata`.
        let written = ariolos_score::vocab::abbreviation_for(name)
            .map_or(format!("\\{name}"), |a| format!("-{a}"));
        let text = piece(&format!("c''1{written}"));
        let v = strict::check_source(&text).unwrap();
        let front = ariolos_engrave::front::build(&text);
        if V1_ARTICULATIONS.contains(&name) {
            assert_eq!(v.errors, [], "{name}");
            assert!(ariolos_engrave::script_names().contains(&name), "{name}");
            let (piece, _) = front.unwrap_or_else(|e| panic!("{name}: {}", e.message));
            let marks = &piece.measures[0].voices[0].events[0].marks;
            assert!(
                matches!(marks.as_slice(), [ariolos_engrave::ir::Mark::Articulation { name: n, .. }] if n == name),
                "{name}: {marks:?}"
            );
        } else {
            let found: Vec<_> = v
                .errors
                .iter()
                .map(|e| (e.code.as_str(), e.what.as_deref()))
                .collect();
            let what = format!("\\{name}");
            assert_eq!(
                found,
                [("music.unsupported", Some(what.as_str()))],
                "{name}"
            );
            assert!(front.is_err(), "{name}: the front draws it");
        }
    }
}

/// A strict piece of one bar in 4/4 on a cello staff, with `head` in the assembly head after
/// the clef and `bar` as the bar.
fn piece_with(head: &str, time: &str, bar: &str) -> String {
    format!(
        "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ title = \"L\" tagline = ##f }}\n\
         mel.1 = {{ {bar} }}\n\
         mel = {{ \\clef bass {head} \\time {time} \\mel.1 | \\bar \"|.\" }}\n\
         \\score {{ \\new Staff \\with {{ midiInstrument = \"cello\" }} \\mel \\layout {{}} \\midi {{}} }}\n"
    )
}

/// The gate's verdict on `text` (no error) against the front's (it reads the text); a refusal
/// must be `music.unsupported` with `what`.
fn same_as_front(text: &str, what: &str, case: &str) {
    let v = strict::check_source(text).unwrap();
    let front = ariolos_engrave::front::build(text);
    assert_eq!(
        v.errors.is_empty(),
        front.is_ok(),
        "{case}: gate {:?}, front {:?}",
        v.errors,
        front.err().map(|e| e.code)
    );
    if let Some(e) = v.errors.first() {
        assert_eq!(
            (e.code.as_str(), e.what.as_deref(), v.errors.len()),
            ("music.unsupported", Some(what), 1),
            "{case}"
        );
    }
}

#[test]
fn meters_are_bounded_as_the_front_reads_them() {
    for time in [
        "1/4",
        "3/4",
        "256/4",
        "257/4",
        "4/3",
        "3/6",
        "7/128",
        "7/256",
        "2,2,3 7/8",
        "3,2,2 7/8",
        "2,2,2 7/8",
        "4 4/4",
        "1,1,1,1 4/4",
    ] {
        let frac = time.rsplit(' ').next().unwrap();
        let (num, den) = frac.split_once('/').unwrap();
        let text = piece_with("\\key c \\major", time, &format!("s1*{num}/{den}"));
        same_as_front(&text, "time:form", time);
    }
}

#[test]
fn keys_are_bounded_as_the_front_reads_them() {
    for step in ["c", "d", "e", "f", "g", "a", "b"] {
        for alter in ["ff", "f", "", "s", "ss"] {
            for mode in V1_MODES {
                let key = format!("\\key {step}{alter} \\{mode}");
                let text = piece_with(&key, "4/4", "c1");
                same_as_front(&text, "key:accidentals", &key);
            }
        }
    }
}

#[test]
fn drum_names_are_the_engravers() {
    let drums = |bar: &str| {
        format!(
            "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ title = \"L\" tagline = ##f }}\n\
             dr.1 = \\drummode {{ {bar} }}\n\
             drumsPart = {{ \\time 4/4 \\dr.1 | \\bar \"|.\" }}\n\
             \\score {{ \\new DrumStaff \\drumsPart \\layout {{}} \\midi {{}} }}\n"
        )
    };
    for name in ariolos_engrave::drum_names() {
        let text = drums(&format!("{name}1"));
        let v = strict::check_source(&text).unwrap();
        assert_eq!(v.errors, [], "{name}");
        assert!(ariolos_engrave::front::build(&text).is_ok(), "{name}");
    }
    // LilyPond's tam-tam has no place in the Ariolos engraver's drum table; a word is no drum.
    for name in ["tt", "foo"] {
        let v = strict::check_source(&drums(&format!("{name}1"))).unwrap();
        let found: Vec<_> = v
            .errors
            .iter()
            .map(|e| (e.code.as_str(), e.what.as_deref()))
            .collect();
        assert_eq!(found, [("drummode", Some(name))], "{name}");
    }
}

#[test]
fn removing_a_local_voice_switch_cannot_change_a_fermata_side() {
    // Voice four places a fermata below. Only stem placement may be discarded.
    let src = piece(r"c''2 \voiceFour d''2\fermata");
    match ariolos_lyimport::import_ly(&src, &Default::default()) {
        Err(ariolos_lyimport::LyError::Refused(issues)) => {
            assert!(
                issues.iter().any(|issue| issue.code == "meaning.notation"),
                "{issues:?}"
            );
        }
        got => panic!("{got:?}"),
    }
    let explicit = src.replace(r"d''2\fermata", r"d''2_\fermata");
    let result = ariolos_lyimport::import_ly(&explicit, &Default::default()).unwrap();
    assert!(result.engravable);
    assert!(result.text.contains(r"_\fermata"), "{}", result.text);
}
