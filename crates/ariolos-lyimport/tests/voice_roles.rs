use ariolos_engrave::{app, front};
use ariolos_lyimport::strict;

const SOURCE: &str = include_str!("../../ariolos-engrave/tests/fixtures/m8/voices-by-order.ly");

#[test]
fn implicit_roles_draw_like_the_explicit_staff_order() {
    let explicit = SOURCE
        .replace(r"upper = { \clef", r"upper = { \voiceOne \clef")
        .replace(r"lower = { \clef", r"lower = { \voiceTwo \clef")
        .replace(r"middle = { \clef", r"middle = { \voiceThree \clef");
    for source in [SOURCE, &explicit] {
        let verdict = strict::check_source(source).unwrap();
        assert!(
            verdict.engravable && verdict.errors.is_empty(),
            "{:?}",
            verdict.errors
        );
        let (piece, warnings) = front::build(source).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        for (stream, role) in [("low", 2), ("mid", 3), ("high", 1)] {
            assert_eq!(
                piece
                    .voices
                    .iter()
                    .find(|v| v.stream == stream)
                    .unwrap()
                    .role,
                Some(role)
            );
        }
    }
    let render = |source: &str| {
        app::engrave(source, &app::Request::default())
            .unwrap()
            .page_svg(0)
    };
    assert_eq!(render(SOURCE), render(&explicit));
}

#[test]
fn mixed_and_duplicate_voice_roles_have_an_actionable_error() {
    let mixed = SOURCE.replace(r"lower = { \clef", r"lower = { \voiceTwo \clef");
    let repeated = mixed
        .replace(r"upper = { \clef", r"upper = { \voiceOne \clef")
        .replace(r"middle = { \clef", r"middle = { \voiceOne \clef");
    for source in [mixed, repeated] {
        let verdict = strict::check_source(&source).unwrap();
        assert!(verdict
            .errors
            .iter()
            .any(|e| e.code == "asm.shape" && e.what.as_deref() == Some("voices:roles")));
        assert_eq!(front::build(&source).unwrap_err().code, "front.voice_role");
    }
}

#[test]
fn the_fourth_voice_keeps_its_role_in_a_silent_bar_and_a_fifth_is_refused() {
    let append = |source: &str, stream: &str, name: &str| {
        let assembly = format!(
            r#"{name} = {{ \clef treble \key c \major \time 4/4 \{stream}.1 | \{stream}.2 | \bar "|." }}"#
        );
        source
            .replace("low.1 =", &format!("{stream}.1 = {{ c'1 }}\nlow.1 ="))
            .replace("low.2 =", &format!("{stream}.2 = {{ s1 }}\nlow.2 ="))
            .replace(r"\score {", &format!("{assembly}\n\\score {{"))
            .replace(
                "  >>",
                &format!("    \\new Voice = \"{name}\" \\{name}\n  >>"),
            )
    };
    let four = append(SOURCE, "four", "tenor");
    let verdict = strict::check_source(&four).unwrap();
    assert!(
        verdict.errors.is_empty() && verdict.engravable,
        "{:?}",
        verdict.errors
    );
    let (piece, _) = front::build(&four).unwrap();
    assert_eq!(
        piece
            .voices
            .iter()
            .find(|v| v.stream == "four")
            .unwrap()
            .role,
        Some(4)
    );
    let five = append(&four, "five", "extra");
    let verdict = strict::check_source(&five).unwrap();
    assert!(
        verdict
            .errors
            .iter()
            .any(|e| e.code == "asm.shape" && e.what.as_deref() == Some("voices:roles")),
        "{:?}",
        verdict.errors
    );
    assert_eq!(front::build(&five).unwrap_err().code, "front.voice_role");
}
