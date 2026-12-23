//! Incoming and outgoing half ties have their own written meaning on each chord member.
use ariolos_lyimport::{meaning, report::Report};

fn score(music: &str) -> String {
    format!("\\language \"english\" \\score {{ \\new Staff {{ {music} }} \\layout {{}} }}")
}

#[test]
fn half_tie_loss_relocation_and_side_changes_are_not_meaning_preserving() {
    for (a, b) in [
        ("c'2~ c'2\\repeatTie", "c'2~ c'2"),
        ("c'2\\laissezVibrer~ c'2", "c'2~ c'2"),
        ("<c'\\repeatTie e'>1", "<c' e'>1\\repeatTie"),
        ("<c'\\laissezVibrer e'>1", "<c' e'\\laissezVibrer>1"),
        ("c'1^\\repeatTie", "c'1_\\repeatTie"),
        ("c'1^\\laissezVibrer", "c'1_\\laissezVibrer"),
    ] {
        let err = meaning::compare(&score(a), &score(b), &Report::new()).unwrap_err();
        assert_eq!(err.code, "meaning.notation", "{a} -> {b}: {err:?}");
    }
}

#[test]
fn a_whole_chords_half_tie_equals_the_same_mark_on_every_head() {
    for mark in ["repeatTie", "laissezVibrer"] {
        let a = score(&format!("<c' e'>1^\\{mark}"));
        let b = score(&format!("<c'^\\{mark} e'^\\{mark}>1"));
        meaning::compare(&a, &b, &Report::new()).unwrap();
    }
}
