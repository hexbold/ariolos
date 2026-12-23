//! Addresses (README, "Addresses"): every item of every fixture carries one,
//! it names something the source has and fits the item's role, derived items are flagged, and
//! every head, tempo, mark, ending, syllable, name and title of the source is addressed by some
//! item, also with resting staves hidden and with player pairs combined (part labels and the
//! combined staves' names are derived). Pages: a system taller than its page is squeezed to
//! fit, and reported when its staves must go into each other's ink, never drawn beyond the page.

use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;

use ariolos_engrave::checks::check;
use ariolos_engrave::combine::{self, PairSpec, Spec};
use ariolos_engrave::dump::dump;
use ariolos_engrave::font::Font;
use ariolos_engrave::ir::{EventKind, Mark, Piece};
use ariolos_engrave::layout::system::{OVERFULL_STAFF_DISTANCE, SQUEEZED_GROUP_DISTANCE, SQUEEZED_STAFF_DISTANCE};
use ariolos_engrave::layout::visibility::HideEmpty;
use ariolos_engrave::layout::{self, Options};
use ariolos_engrave::scene::*;
use ariolos_engrave::svg::{page_svg, SvgOptions, TextMode};
use ariolos_engrave::{front, notation};

fn font() -> &'static Font {
    ariolos_engrave::DEFAULT_FONT.font()
}

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Every m1 to m4 and m7 fixture the front end builds.
fn pieces() -> Vec<(String, Piece)> {
    let mut out = Vec::new();
    for d in ["m1", "m2", "m3", "m4", "m7"] {
        let mut files: Vec<PathBuf> = std::fs::read_dir(crate_dir().join("tests/fixtures").join(d))
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "ly"))
            .collect();
        files.sort();
        for f in files {
            let src = std::fs::read_to_string(&f).unwrap();
            if let Ok((piece, _)) = front::build(&src) {
                out.push((format!("{d}/{}", f.file_stem().unwrap().to_string_lossy()), piece));
            }
        }
    }
    assert!(out.len() > 120, "{} fixtures", out.len());
    out
}

fn all_items(eng: &Engraving) -> impl Iterator<Item = &Item> {
    eng.pages.iter().flat_map(|p| p.items.iter().chain(p.systems.iter().flat_map(|s| s.items.iter())))
}

/// Roles drawn only because of something else: always derived.
fn always_derived(role: Role) -> bool {
    matches!(role, Role::StaffLine | Role::LedgerLine | Role::Brace | Role::Bracket | Role::SystemBar)
}

/// Roles that are the thing itself: never derived.
fn never_derived(role: Role) -> bool {
    matches!(
        role,
        Role::NoteHead
            | Role::Stem
            | Role::Flag
            | Role::Beam
            | Role::Accidental
            | Role::Dot
            | Role::Rest
            | Role::Tie
            | Role::Glissando
            | Role::Articulation
            | Role::Dynamic
            | Role::Hairpin
            | Role::Tempo
            | Role::RehearsalMark
            | Role::TextMark
            | Role::Tuplet
            | Role::InstrumentName
            | Role::Lyric
            | Role::GraceSlash
            | Role::Volta
            | Role::Title
    )
}

/// The name of a staff that carries a combined pair: derived, since no source name says it.
fn combined_name(piece: &Piece, it: &Item) -> bool {
    match it.addr.target {
        Target::Staff { staff, part: NamePart::Name | NamePart::Short } => {
            it.role == Role::InstrumentName && piece.staves.iter().any(|st| st.merged_into == Some(usize::from(staff)))
        }
        _ => false,
    }
}

/// Whether an item's address names something the piece has and fits the item's role.
fn resolve(piece: &Piece, eng: &Engraving, it: &Item) -> Result<(), String> {
    let a = it.addr;
    let role = it.role;
    if always_derived(role) && !a.derived {
        return Err("should be derived".into());
    }
    if combined_name(piece, it) != a.derived && role == Role::InstrumentName {
        return Err(if a.derived { "should not be derived" } else { "a combined staff's name should be derived" }.into());
    }
    if never_derived(role) && role != Role::InstrumentName && a.derived {
        return Err("should not be derived".into());
    }
    let need = |ok: bool, what: &str| if ok { Ok(()) } else { Err(what.to_string()) };
    match a.target {
        Target::None => Err("no address".into()),
        Target::Event { element, part } => {
            let el = eng.elements.get(element as usize).ok_or("element out of range")?;
            let ev = piece
                .measures
                .iter()
                .filter(|m| m.label == el.label)
                .flat_map(|m| m.voices.iter())
                .filter(|vm| piece.voices[vm.voice].stream == el.stream)
                .flat_map(|vm| vm.events.iter())
                .find(|e| e.src.index == el.index)
                .ok_or("no such event")?;
            match part {
                EventPart::Whole => need(
                    matches!(role, Role::Stem | Role::Flag | Role::Dot | Role::Rest | Role::GraceSlash | Role::Slur),
                    "the event as a whole draws stems, flags, dots, rests, slashes (and implied slurs)",
                ),
                EventPart::Head(k) => {
                    let EventKind::Chord(heads) = &ev.kind else { return Err("a head of no chord".into()) };
                    need((k as usize) < heads.len(), "head out of range")?;
                    need(matches!(role, Role::NoteHead | Role::Accidental | Role::LedgerLine), "role of a head")
                }
                EventPart::Tie(k) => {
                    let EventKind::Chord(heads) = &ev.kind else { return Err("a tie of no chord".into()) };
                    need(heads.get(k as usize).is_some_and(|h| h.tie), "no tie starts at that head")?;
                    need(role == Role::Tie, "role of a tie")
                }
                EventPart::Mark(k) => {
                    let m = ev.marks.get(k as usize).ok_or("mark out of range")?;
                    let fits = match role {
                        Role::Articulation => {
                            matches!(m, Mark::Articulation { .. } | Mark::Fingering { .. } | Mark::Breath(_))
                        }
                        Role::Dynamic => matches!(m, Mark::Dynamic(_) | Mark::TextSpan { .. }),
                        Role::Hairpin => matches!(m, Mark::HairpinStart { .. } | Mark::TextSpan { .. }),
                        Role::Text => matches!(m, Mark::Text { .. }),
                        Role::Glissando => *m == Mark::Glissando,
                        Role::Slur => matches!(m, Mark::SlurStart { .. } | Mark::PhrasingStart { .. }),
                        Role::Tie => matches!(m, Mark::RepeatTie { .. } | Mark::LaissezVibrer { .. }),
                        Role::Beam => matches!(m, Mark::TremoloPair { start: true, .. }),
                        Role::Other => matches!(
                            m,
                            Mark::Tremolo { .. } | Mark::Arpeggio | Mark::SustainOn | Mark::SustainOff
                        ),
                        _ => false,
                    };
                    need(fits, &format!("{role:?} drawn for {m:?}"))
                }
                EventPart::Beam => need(role == Role::Beam, "role of a beam"),
                EventPart::Tuplet(_) => need(role == Role::Tuplet, "role of a tuplet"),
                EventPart::Label => need(
                    a.derived && role == Role::Text && ev.part_label.is_some(),
                    "a derived text on an event with a part label",
                ),
            }
        }
        Target::Syllable { line, syllable, part } => {
            let s = piece.lyrics.get(line as usize).and_then(|l| l.syllables.get(syllable as usize)).ok_or("no such syllable")?;
            need(role == Role::Lyric, "role of a syllable")?;
            match part {
                SyllablePart::Text => need(matches!(it.shape, Shape::Text { .. } | Shape::Glyph { .. }), "syllable text or elision"),
                SyllablePart::Stanza => need(s.stanza.is_some() && matches!(it.shape, Shape::Text { .. }), "verse label"),
                SyllablePart::Hyphen => need(s.hyphen, "no hyphen"),
                SyllablePart::Extender => need(s.extender, "no extender"),
            }
        }
        Target::Measure { label, part } => {
            let m = piece.measures.iter().find(|m| m.label == label).ok_or("no such measure")?;
            let staves = piece.staves.len() as u16;
            match part {
                MeasurePart::Whole => need(a.derived && matches!(role, Role::Text | Role::SystemBar), "bar numbers and system bars"),
                MeasurePart::Tempo => need(m.tempo.is_some() && role == Role::Tempo, "tempo"),
                MeasurePart::TempoChange(k) => need((k as usize) < m.tempo_changes.len() && role == Role::Tempo, "tempo change"),
                MeasurePart::Mark => need(m.mark.is_some() && role == Role::RehearsalMark, "rehearsal mark"),
                MeasurePart::BarMark(k) => {
                    let bm = m.bar_marks.get(k as usize).ok_or("no such bar mark")?;
                    let sign = matches!(
                        bm.content,
                        ariolos_engrave::ir::BarMarkContent::Glyph { .. }
                    );
                    need(
                        role == if sign {
                            Role::RehearsalMark
                        } else {
                            Role::TextMark
                        },
                        "bar mark",
                    )
                }
                MeasurePart::Clef(s) => need(s < staves && role == Role::Clef, "clef"),
                MeasurePart::ClefChange { staff, change } => need(
                    m.clef_changes.get(change as usize).is_some_and(|c| c.staff == staff as usize) && role == Role::Clef,
                    "clef change",
                ),
                MeasurePart::Ottava(s) => need(s < staves && role == Role::Ottava, "ottava"),
                MeasurePart::OttavaChange { staff, change } => need(
                    m.ottava_changes.get(change as usize).is_some_and(|c| c.staff == staff as usize) && role == Role::Ottava,
                    "ottava change",
                ),
                MeasurePart::Key(s) => need(s < staves && role == Role::KeySignature, "key"),
                MeasurePart::Time => need(role == Role::TimeSignature, "time"),
                MeasurePart::Bar => need(role == Role::BarLine, "bar line"),
            }
        }
        Target::Repeat { repeat, part } => {
            let r = piece.repeats.get(repeat as usize).ok_or("no such repeat")?;
            match part {
                RepeatPart::Start => need(role == Role::BarLine, "repeat sign"),
                // The closing sign, and the count over it of a repeat played three times or
                // more without endings.
                RepeatPart::End => need(
                    role == Role::BarLine
                        || (role == Role::Volta && r.endings.is_empty() && r.times >= 3),
                    "repeat sign",
                ),
                // Each ending but the last closes with the sign, a lone ending too.
                RepeatPart::EndingEnd(j) => need(
                    ((j as usize) + 1 < r.endings.len() || r.endings.len() == 1)
                        && role == Role::BarLine,
                    "ending's repeat sign",
                ),
                RepeatPart::Ending(j) => need((j as usize) < r.endings.len() && role == Role::Volta, "volta"),
            }
        }
        Target::Staff { staff, part } => {
            let st = piece.staves.get(staff as usize).ok_or("no such staff")?;
            match part {
                NamePart::Whole => need(matches!(role, Role::StaffLine | Role::LedgerLine), "staff lines"),
                NamePart::Name => need(st.name.is_some() && role == Role::InstrumentName, "name"),
                NamePart::Short => need(st.short_name.is_some() && role == Role::InstrumentName, "short name"),
            }
        }
        Target::Group { group, part } => {
            let g = piece.groups.get(group as usize).ok_or("no such group")?;
            match part {
                NamePart::Whole => need(matches!(role, Role::Brace | Role::Bracket), "delimiter"),
                NamePart::Name => need(g.name.is_some() && role == Role::InstrumentName, "group name"),
                NamePart::Short => need(g.short_name.is_some() && role == Role::InstrumentName, "group short name"),
            }
        }
        Target::Header(f) => {
            need(piece.header.text(f).is_some() && role == Role::Title, "header field")
        }
    }
}

/// The addresses the source asks for that some item must carry: every chord head, every tempo,
/// tempo change and rehearsal mark, every ending, every syllable and each hyphen between two
/// syllables of one system... kept to what is drawn whatever the breaks: heads, tempos, marks,
/// endings, syllables, the first system's names and the title block.
fn expected(piece: &Piece, eng: &Engraving) -> Vec<String> {
    let mut out = Vec::new();
    for m in &piece.measures {
        for vm in &m.voices {
            for e in &vm.events {
                if let EventKind::Chord(heads) = &e.kind {
                    for k in 0..heads.len() {
                        out.push(format!("n:{}/h{k}", e.src.id()));
                    }
                }
            }
        }
        if m.tempo.is_some() {
            out.push(format!("m:{}/tempo", m.label));
        }
        for k in 0..m.tempo_changes.len() {
            out.push(format!("m:{}/tempo.{k}", m.label));
        }
        if m.mark.is_some() {
            out.push(format!("m:{}/mark", m.label));
        }
    }
    for (r, rep) in piece.repeats.iter().enumerate() {
        for j in 0..rep.endings.len() {
            out.push(format!("r:{r}/e{j}"));
        }
    }
    for (l, line) in piece.lyrics.iter().enumerate() {
        for (s, syl) in line.syllables.iter().enumerate() {
            if !syl.text.trim().is_empty() {
                out.push(format!("l:{l}:{s}"));
            }
        }
    }
    if eng.pages.first().is_some_and(|p| !p.items.is_empty()) {
        for f in HeaderField::ALL {
            if piece.header.text(f).is_some_and(|t| !t.trim().is_empty()) {
                out.push(format!("h:{}", f.name()));
            }
        }
    }
    out
}

/// Every pair of neighbouring single-voice staves named explicitly, and the pairs found by name:
/// combining on as much music as the pieces hold (most such pairs are refused, by clef or group).
fn every_pair(piece: &Piece) -> Spec {
    let single = |s: usize| {
        let on: Vec<&str> = piece.voices.iter().filter(|v| v.staff == s && !v.pedal).map(|v| v.stream.as_str()).collect();
        (on.len() == 1).then(|| on[0].to_string())
    };
    let mut pairs = Vec::new();
    let mut s = 0;
    while s + 1 < piece.staves.len() {
        if let (Some(a), Some(b)) = (single(s), single(s + 1)) {
            pairs.push(PairSpec { streams: [a, b], name: None, short: None });
            s += 2;
        } else {
            s += 1;
        }
    }
    Spec { auto: true, pairs, skip: Vec::new() }
}

#[test]
fn every_item_has_an_address_that_names_its_owner() {
    let f = font();
    let mut failures = Vec::new();
    let mut counted = 0usize;
    // Pairs combined in the fixtures.
    let mut combined = 0usize;
    for (name, source) in pieces() {
        // The paged view, the strip, and the paged view with every resting staff hidden; then,
        // where some pair combines, the same three with the pairs combined.
        let hidden = Options { hide_empty: HideEmpty::All, ..Options::default() };
        let mut runs: Vec<(&str, &Piece, Options)> =
            vec![("paged", &source, Options::default()), ("endless", &source, Options::endless()), ("paged, hiding", &source, hidden.clone())];
        let out = combine::apply(&source, &every_pair(&source));
        if !out.pairs.is_empty() {
            if !name.starts_with("pieces/") {
                combined += out.pairs.len();
            }
            runs.push(("paged, combined", &out.piece, Options::default()));
            runs.push(("endless, combined", &out.piece, Options::endless()));
            runs.push(("paged, combined, hiding", &out.piece, hidden));
        }
        for (view, piece, opts) in runs {
            let notated = notation::notate(piece);
            let eng = layout::layout(piece, &notated, f, &opts);
            let mut seen: HashSet<String> = HashSet::new();
            for it in all_items(&eng) {
                counted += 1;
                let text = eng.address(&it.addr);
                if let Err(e) = resolve(piece, &eng, it) {
                    failures.push(format!("{name} ({view}): {:?} at {text:?}: {e}", it.role));
                    continue;
                }
                seen.insert(text);
            }
            // Names of the first system (long names) in the paged view: of the staves it shows.
            let mut want = expected(piece, &eng);
            if opts.view != layout::View::Endless {
                let first = eng.pages.iter().flat_map(|p| p.systems.first()).next();
                let shown = |s: usize| first.is_none_or(|sys| sys.staves.is_empty() || sys.staves.contains(&(s as u16)));
                for (s, st) in piece.staves.iter().enumerate() {
                    if shown(s) && st.merged_into.is_none() && st.name.as_deref().is_some_and(|n| !n.trim().is_empty()) {
                        want.push(format!("s:{s}/name"));
                    }
                }
                for (g, gr) in piece.groups.iter().enumerate() {
                    if (gr.first..=gr.last).any(shown) && gr.name.as_deref().is_some_and(|n| !n.trim().is_empty()) {
                        want.push(format!("g:{g}/name"));
                    }
                }
            }
            for w in want {
                if !seen.contains(&w) {
                    failures.push(format!("{name} ({view}): nothing drawn for {w}"));
                }
            }
            // The checks agree (`address.missing`), and nothing leaves the page.
            for x in check(&eng, f) {
                failures.push(format!("{name} ({view}): {x}"));
            }
        }
    }
    assert!(counted > 20_000, "{counted} items");
    assert!(combined > 20, "{combined} pairs combined in the fixtures");
    failures.truncate(40);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A small piece to read addresses off: a key change, a clef change inside a bar, tempo and
/// mark, a repeat with two endings across a line break, a hairpin, a slur and a tie across that
/// break, lyrics with an extender across it, and piano names.
const SAMPLE: &str = r#"\version "2.26.0"
\language "english"
\header { title = "Addresses" composer = "Test" tagline = ##f }
upper.1 = { c''4 d''4 e''4 f''4 }
upper.2 = { g''2\< a''2 }
upper.3 = { b''1~ }
upper.4 = { b''2\! a''4 g''4 }
upper.5 = { f''4 g''4 a''4 b''4 }
upper.6 = { c'''1 }
lower.1 = { c4( e4 g4 c'4) }
lower.2 = { b,2 \clef treble g'2 }
lower.3 = { g'1 }
lower.4 = { f'1 }
lower.5 = { \clef bass d1 }
lower.6 = { c1 }
verse = \lyricmode { a b c d e f long __ x y }
upper = { \clef treble \key c \major \time 4/4 \tempo "Allegro" 4 = 120 \upper.1 | \upper.2 | \repeat volta 2 { \upper.3 | } \alternative { { \upper.4 | } { \key g \major \upper.5 | } } \upper.6 | \bar "|." }
lower = { \clef bass \key c \major \time 4/4 \lower.1 | \lower.2 | \repeat volta 2 { \lower.3 | } \alternative { { \lower.4 | } { \key g \major \lower.5 | } } \lower.6 | \bar "|." }
\score {
  \new PianoStaff \with { instrumentName = "Piano" shortInstrumentName = "Pno." midiInstrument = "acoustic grand" } <<
    \new Staff << \new Voice = "melody" \upper >>
    \new Lyrics \lyricsto "melody" \verse
    \new Staff \lower
  >>
  \layout { }
  \midi { }
}
"#;

#[test]
fn addresses_follow_the_scheme() {
    let piece = front::build(SAMPLE).unwrap_or_else(|e| panic!("{e}")).0;
    let notated = notation::notate(&piece);
    // A narrow page, so the line breaks inside the repeat.
    let mut opts = Options::default();
    if let layout::View::Pages(p) = &mut opts.view {
        p.width_mm = 120.0;
    }
    let eng = layout::layout(&piece, &notated, font(), &opts);
    assert!(check(&eng, font()).is_empty(), "{:?}", check(&eng, font()));
    let systems: Vec<&System> = eng.pages.iter().flat_map(|p| p.systems.iter()).collect();
    assert!(systems.len() >= 2, "{} systems", systems.len());
    // Without hiding or combining a system names no staves, and `top_of` reads `staff_tops`.
    for s in &systems {
        assert!(s.staves.is_empty());
        for staff in 0..=s.staff_tops.len() {
            assert_eq!(s.top_of(staff), s.staff_tops.get(staff).copied());
        }
    }
    let of = |s: &System, role: Role| -> BTreeSet<String> {
        s.items.iter().filter(|i| i.role == role).map(|i| format!("{}{}", if i.addr.derived { "~" } else { "" }, eng.address(&i.addr))).collect()
    };
    let everywhere = |role: Role| -> BTreeSet<String> { systems.iter().flat_map(|s| of(s, role)).collect() };
    let has = |set: &BTreeSet<String>, a: &str| set.contains(a);

    // Notes, heads, ties, slurs, hairpins, beams.
    let heads = everywhere(Role::NoteHead);
    assert!(has(&heads, "n:upper.1:0/h0") && has(&heads, "n:lower.6:0/h0"), "{heads:?}");
    assert!(has(&everywhere(Role::Stem), "n:upper.1:0"));
    assert!(has(&everywhere(Role::Tie), "n:upper.3:0/t0"));
    assert!(has(&everywhere(Role::Slur), "n:lower.1:0/m0"));
    assert!(has(&everywhere(Role::Hairpin), "n:upper.2:0/m0"));
    assert!(has(&everywhere(Role::Accidental), "n:upper.5:0/h0"));
    // Measure-level items.
    assert!(has(&everywhere(Role::Tempo), "m:1/tempo"));
    assert!(has(&everywhere(Role::TimeSignature), "m:1/time"));
    let clefs = everywhere(Role::Clef);
    assert!(has(&clefs, "m:1/clef@0") && has(&clefs, "m:1/clef@1"), "{clefs:?}");
    assert!(has(&clefs, "m:2/clef@1.0") && has(&clefs, "m:5/clef@1"), "{clefs:?}");
    let keys = everywhere(Role::KeySignature);
    assert!(has(&keys, "m:5/key@0") && has(&keys, "m:5/key@1"), "{keys:?}");
    let bars = everywhere(Role::BarLine);
    for a in ["m:1/bar", "m:6/bar", "r:0/start", "r:0/e0/end"] {
        assert!(has(&bars, a), "{a} in {bars:?}");
    }
    let voltas = everywhere(Role::Volta);
    assert!(has(&voltas, "r:0/e0") && has(&voltas, "r:0/e1"), "{voltas:?}");
    // Labels, lyrics, header.
    assert!(has(&of(systems[0], Role::InstrumentName), "g:0/name"));
    assert!(has(&of(systems[1], Role::InstrumentName), "g:0/short"));
    assert!(has(&of(systems[0], Role::Brace), "~g:0"));
    assert!(has(&of(systems[1], Role::SystemBar), &format!("~m:{}", piece.measures[systems[1].first_measure].label)));
    let lyrics = everywhere(Role::Lyric);
    assert!(has(&lyrics, "l:0:0") && has(&lyrics, "l:0:6/extender"), "{lyrics:?}");
    let titles: BTreeSet<String> = eng.pages[0].items.iter().map(|i| eng.address(&i.addr)).collect();
    assert_eq!(titles, BTreeSet::from(["h:title".to_string(), "h:composer".to_string()]));
    // Derived: staff lines, the second system's clefs repeating earlier changes, its bar number.
    let s1 = systems[1];
    assert!(of(s1, Role::StaffLine).iter().all(|a| a.starts_with("~s:")));
    let first = &piece.measures[s1.first_measure];
    let start: Vec<&Item> = s1
        .items
        .iter()
        .filter(|i| i.role == Role::Clef && ariolos_engrave::dump::item_bounds(&i.shape, font()).x0 < 3.0)
        .collect();
    // One clef for each staff the system shows (all of them when it names none).
    let shown = if s1.staves.is_empty() { piece.staves.len() } else { s1.staves.len() };
    assert_eq!(start.len(), shown);
    for c in start {
        // A clef at the line start is the change of that measure, or derived from an earlier one.
        let a = eng.address(&c.addr);
        assert!(c.addr.derived || a.starts_with(&format!("m:{}/", first.label)), "{a}");
    }
    assert!(of(s1, Role::Text).contains(&format!("~m:{}", first.label)), "bar number {:?}", of(s1, Role::Text));
}

/// Addresses in the dump (a field after the staff, `~` when derived) and in the score view's
/// SVG (one `data-a` per item, `data-role`, `data-derived`), left out of downloads.
#[test]
fn addresses_reach_the_dump_and_the_svg() {
    let piece = front::build(SAMPLE).unwrap().0;
    let eng = layout::layout(&piece, &notation::notate(&piece), font(), &Options::default());
    let d = dump(&eng, font());
    assert!(d.starts_with("#ariolos-engrave-dump 2\n"));
    let mut derived = 0;
    for l in d.lines().filter(|l| l.starts_with("ITEM ")) {
        let a = l.split(' ').nth(6).unwrap();
        assert!(a != "-" && a.contains(':'), "{l}");
        derived += usize::from(a.starts_with('~'));
    }
    assert!(derived > 10);
    for (p, page) in eng.pages.iter().enumerate() {
        let items = page.items.len() + page.systems.iter().map(|s| s.items.len()).sum::<usize>();
        let app = page_svg(&eng, p, font(), &SvgOptions { standalone: false, ids: true, text: TextMode::Font });
        assert_eq!(app.matches(" data-a=\"").count(), items, "page {p}");
        assert_eq!(app.matches(" data-role=\"").count(), items, "page {p}");
        let staff_lines = page.systems.iter().flat_map(|s| s.items.iter()).filter(|i| i.role == Role::StaffLine).count();
        assert!(app.matches(" data-derived=\"1\"").count() >= staff_lines);
        assert!(app.contains(" data-role=\"note_head\" data-e=\"upper.1:0\" data-a=\"n:upper.1:0/h0\""));
        let download = page_svg(&eng, p, font(), &SvgOptions { standalone: true, ids: false, text: TextMode::Outlines });
        assert!(!download.contains("data-a") && !download.contains("data-role"));
    }
}

/// `staves` ungrouped one-bar staves of `notes` in clef `clef`, or all in one `StaffGroup`.
fn tall(staves: usize, grouped: bool, clef: &str, notes: &str) -> Piece {
    let mut src = String::from("\\version \"2.26.0\"\n\\language \"english\"\n\\header { tagline = ##f }\n");
    let names: Vec<String> = (0..staves).map(|k| format!("part{}", (b'a' + k as u8) as char)).collect();
    for n in &names {
        src.push_str(&format!("{n}.1 = {{ {notes} }}\n"));
    }
    for n in &names {
        src.push_str(&format!("{n} = {{ \\clef {clef} \\key c \\major \\time 4/4 \\{n}.1 | \\bar \"|.\" }}\n"));
    }
    let body: String = names
        .iter()
        .enumerate()
        .map(|(k, n)| format!("\\new Staff \\with {{ instrumentName = \"S{k}\" shortInstrumentName = \"S{k}\" midiInstrument = \"violin\" }} \\{n}\n"))
        .collect();
    let body = if grouped { format!("\\new StaffGroup << {body} >>") } else { format!("<< {body} >>") };
    src.push_str(&format!("\\score {{ {body} \\layout {{}} \\midi {{}} }}\n"));
    front::build(&src).unwrap_or_else(|e| panic!("{e}\n{src}")).0
}

fn gaps(sys: &System) -> Vec<f32> {
    sys.staff_tops.windows(2).map(|w| w[1] - w[0]).collect()
}

#[test]
fn a_system_taller_than_its_page_is_squeezed_to_fit() {
    let f = font();
    // 19 staves 9 sp apart need 166 sp of the page's 158: squeezed below 9, not below 8 (bass
    // clefs leave the staves room to come nearer).
    let piece = tall(19, false, "bass", "c1");
    let eng = layout::layout(&piece, &notation::notate(&piece), f, &Options::default());
    assert_eq!(eng.pages.len(), 1);
    assert!(eng.warnings.is_empty(), "{:?}", eng.warnings);
    let sys = &eng.pages[0].systems[0];
    let g = gaps(sys);
    assert!(g.iter().all(|&d| (SQUEEZED_GROUP_DISTANCE - 1e-3..9.0 - 0.1).contains(&d)), "{g:?}");
    assert!(check(&eng, f).is_empty(), "{:?}", check(&eng, f));
    // In a group the staves may come to 7 sp (LilyPond's minimum distance inside a group).
    let piece = tall(22, true, "bass", "c1");
    let eng = layout::layout(&piece, &notation::notate(&piece), f, &Options::default());
    assert!(eng.warnings.is_empty(), "{:?}", eng.warnings);
    let g = gaps(&eng.pages[0].systems[0]);
    assert!(g.iter().all(|&d| (SQUEEZED_STAFF_DISTANCE - 1e-3..SQUEEZED_GROUP_DISTANCE).contains(&d)), "{g:?}");
    assert!(check(&eng, f).is_empty(), "{:?}", check(&eng, f));
    // The ink's least distances hold: treble clefs stand 8.4 sp apart at the least (a tail
    // over the next clef's head, a space of white between), so 19 staves of them fit with no
    // ink touching, and 22 do not.
    let piece = tall(19, false, "treble", "c''1");
    let eng = layout::layout(&piece, &notation::notate(&piece), f, &Options::default());
    assert!(eng.warnings.is_empty(), "{:?}", eng.warnings);
    let g = gaps(&eng.pages[0].systems[0]);
    assert!(g.iter().all(|&d| d < 9.0 - 0.1 && d > 8.3), "{g:?}");
    assert!(check(&eng, f).is_empty(), "{:?}", check(&eng, f));
    let piece = tall(22, true, "treble", "c''1");
    let eng = layout::layout(&piece, &notation::notate(&piece), f, &Options::default());
    assert_eq!(eng.warnings.len(), 1, "{:?}", eng.warnings);
}

#[test]
fn an_overfull_system_is_reported_not_drawn_off_the_page() {
    let f = font();
    // 26 staves: even 8 sp apart they need 204 sp. Squeezed into each other's ink, with a
    // warning, never below the page's foot.
    let piece = tall(26, false, "treble", "c''1");
    let eng = layout::layout(&piece, &notation::notate(&piece), f, &Options::default());
    assert_eq!(eng.pages.len(), 1);
    assert_eq!(eng.warnings.len(), 1, "{:?}", eng.warnings);
    let w = &eng.warnings[0];
    assert_eq!((w.code, w.at.as_deref()), ("layout.overfull", Some("page 1")), "{w}");
    let g = gaps(&eng.pages[0].systems[0]);
    assert!(g.iter().all(|&d| (OVERFULL_STAFF_DISTANCE - 1e-3..SQUEEZED_GROUP_DISTANCE).contains(&d)), "{g:?}");
    assert!(check(&eng, f).is_empty(), "{:?}", check(&eng, f));
    // The endless view has no page to fit: plain distances, no warning.
    let eng = layout::layout(&piece, &notation::notate(&piece), f, &Options::endless());
    assert!(eng.warnings.is_empty());
    assert!(gaps(&eng.pages[0].systems[0]).iter().all(|&d| d >= 9.0 - 1e-3));
}

