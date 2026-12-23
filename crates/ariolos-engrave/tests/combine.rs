//! The combine pass (`combine::apply`) at the piece level, on every fixture and the combine
//! fixtures (`tests/fixtures/m7/combine-*.ly`): an empty spec changes nothing; every sound stays
//! (a hidden chord has an identical printed twin); a second pass changes nothing; each applied
//! pair merges one staff; a pair left on two staves warns once. The combine fixtures engrave
//! cleanly without combining.
//!
//! Engraved (`app::Display::combine`): the scene checks pass (labels never overlap), each label
//! is drawn once, derived, above its staff; survivors keep their anchors at their own tokens;
//! measure boxes keep `k` and `n`; one bar holds one voice and two; with hiding, a combined staff
//! hides only when both players rest; equal hairpins of the two players are drawn once.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use ariolos_engrave::app::{self, Display, Request};
use ariolos_engrave::checks::check;
use ariolos_engrave::combine::{self, Combined, PairSpec, Spec};
use ariolos_engrave::ir::{EventKind, Mark, PartLabel, Piece, Sound};
use ariolos_engrave::layout::visibility::HideEmpty;
use ariolos_engrave::layout::{self, Options};
use ariolos_engrave::scene::{Engraving, EventPart, Item, Role, Shape, System, Target};
use ariolos_engrave::source::Lines;
use ariolos_engrave::{front, notation, DEFAULT_FONT};
use ariolos_score::frac::Frac;

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn ly_files(dir: &Path, prefix: &str) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "ly") && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(prefix)))
        .collect();
    files.sort();
    files
}

/// The combine fixtures: name, source, piece.
fn combine_fixtures() -> Vec<(String, String, Piece)> {
    let files = ly_files(&crate_dir().join("tests/fixtures/m7"), "combine-");
    assert_eq!(files.len(), 14, "{files:?}");
    files
        .into_iter()
        .map(|f| {
            let src = std::fs::read_to_string(&f).unwrap();
            let name = f.file_stem().unwrap().to_string_lossy().into_owned();
            let piece = front::build(&src).unwrap_or_else(|e| panic!("{name}: {e}")).0;
            (name, src, piece)
        })
        .collect()
}

/// Every fixture the front end builds, m1 to m4 and m7.
fn all_fixtures() -> Vec<(String, Piece)> {
    let mut out = Vec::new();
    for d in ["m1", "m2", "m3", "m4", "m7"] {
        for f in ly_files(&crate_dir().join("tests/fixtures").join(d), "") {
            let src = std::fs::read_to_string(&f).unwrap();
            if let Ok((piece, _)) = front::build(&src) {
                out.push((format!("{d}/{}", f.file_stem().unwrap().to_string_lossy()), piece));
            }
        }
    }
    assert!(out.len() > 130, "{} fixtures", out.len());
    out
}

fn auto() -> Spec {
    Spec { auto: true, ..Spec::default() }
}

/// Every pair of neighbouring single-voice staves, named explicitly, and the found ones: the
/// pass on as much music as the fixtures hold (most such pairs are refused, by clef or group).
fn every_neighbour(piece: &Piece) -> Spec {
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

/// What a chord sounds: onset, duration and its heads' sounds, sorted.
type Sounding = (usize, Frac, Frac, Vec<Sound>);

fn sounds(kind: &EventKind) -> Option<Vec<Sound>> {
    match kind {
        EventKind::Chord(heads) => {
            let mut s: Vec<Sound> = heads.iter().map(|h| h.sound).collect();
            s.sort();
            Some(s)
        }
        _ => None,
    }
}

/// Per applied pair and measure: events keep their timing, value, grace and source; a printed
/// chord is the source chord; a hidden chord is a spacer whose identical twin the other player
/// prints; so the sounds over both players are the printed ones plus the hidden twins'. Hidden
/// events keep only `\!`. The second player's staff is merged and empty.
fn assert_sound_kept(name: &str, src: &Piece, out: &Combined) {
    for pair in &out.pairs {
        let voice = |s: &str| src.voices.iter().position(|v| v.stream == s).unwrap();
        let players = [voice(&pair.streams[0]), voice(&pair.streams[1])];
        let (mut before, mut after): (Vec<Sounding>, Vec<Sounding>) = (Vec::new(), Vec::new());
        for (k, (m, mo)) in src.measures.iter().zip(&out.piece.measures).enumerate() {
            assert_eq!(m.voices.len(), mo.voices.len(), "{name}");
            for (p, &v) in players.iter().enumerate() {
                let Some(slot) = m.voices.iter().position(|vm| vm.voice == v) else { continue };
                for (i, (e, eo)) in m.voices[slot].events.iter().zip(&mo.voices[slot].events).enumerate() {
                    let at = format!("{name} {} {}.{}:{i}", pair.streams[p], m.label, k);
                    assert_eq!((e.onset, e.dur, e.written, e.grace, &e.src), (eo.onset, eo.dur, eo.written, eo.grace, &eo.src), "{at}");
                    assert!(eo.sub <= 2, "{at}");
                    let Some(s) = sounds(&e.kind) else {
                        assert!(matches!(eo.kind, EventKind::Spacer) || eo.kind == e.kind, "{at}");
                        continue;
                    };
                    before.push((k, e.onset, e.dur, s.clone()));
                    if eo.kind == e.kind {
                        after.push((k, eo.onset, eo.dur, s));
                        continue;
                    }
                    assert_eq!(eo.kind, EventKind::Spacer, "{at}");
                    assert!(eo.marks.iter().all(|x| *x == Mark::HairpinEnd), "{at}: {:?}", eo.marks);
                    // The twin: the other player's printed chord, identical.
                    let other = m.voices.iter().position(|vm| vm.voice == players[1 - p]).expect("a twin's bar");
                    let twin = mo.voices[other].events.iter().find(|t| {
                        t.kind == e.kind && t.onset == e.onset && t.dur == e.dur && t.written == e.written && t.grace == e.grace
                    });
                    let twin = twin.unwrap_or_else(|| panic!("{at}: a hidden chord without a printed twin"));
                    after.push((k, twin.onset, twin.dur, sounds(&twin.kind).unwrap()));
                }
            }
        }
        before.sort();
        after.sort();
        assert_eq!(before, after, "{name} {:?}", pair.streams);
        let [a, b] = pair.staves;
        assert_eq!(out.piece.staves[b].merged_into, Some(a), "{name}");
        assert!(out.piece.voices.iter().all(|v| v.staff != b), "{name}");
        assert_eq!(out.piece.voices[players[1]].staff, a, "{name}");
    }
}

/// The combine fixtures are ordinary scores: they engrave without a warning and pass the scene
/// checks in the default mode.
#[test]
fn the_combine_fixtures_engrave_cleanly_without_combining() {
    let font = DEFAULT_FONT.font();
    for (name, src, piece) in combine_fixtures() {
        let (_, warnings) = front::build(&src).unwrap();
        assert!(warnings.is_empty(), "{name}: {warnings:?}");
        let eng = layout::layout(&piece, &notation::notate(&piece), font, &Options::default());
        let findings = check(&eng, font);
        assert!(findings.is_empty(), "{name}: {findings:?}");
    }
}

#[test]
fn an_empty_spec_changes_nothing() {
    for (name, piece) in all_fixtures() {
        let out = combine::apply(&piece, &Spec::default());
        assert_eq!(out.piece, piece, "{name}");
        assert!(out.warnings.is_empty() && out.pairs.is_empty(), "{name}");
    }
}

/// Sounds, a second pass and the staff count, with the found pairs and with every neighbouring
/// pair named.
#[test]
fn sounds_stay_a_second_pass_changes_nothing_and_each_pair_merges_one_staff() {
    let mut applied = 0;
    for (name, piece) in all_fixtures() {
        for spec in [auto(), every_neighbour(&piece)] {
            let out = combine::apply(&piece, &spec);
            assert_sound_kept(&name, &piece, &out);
            let shown = |p: &Piece| p.staves.iter().filter(|s| s.merged_into.is_none()).count();
            assert_eq!(shown(&out.piece), shown(&piece) - out.pairs.len(), "{name}");
            let again = combine::apply(&out.piece, &spec);
            assert_eq!(again.piece, out.piece, "{name}");
            assert!(again.pairs.is_empty(), "{name}");
            applied += out.pairs.len();
        }
    }
    assert!(applied > 30, "{applied} pairs");
}

fn labels(c: &Combined) -> Vec<String> {
    let mut out = Vec::new();
    for m in &c.piece.measures {
        for vm in &m.voices {
            for (i, e) in vm.events.iter().enumerate() {
                if let Some(l) = e.part_label {
                    let text = match l {
                        PartLabel::ADue => "a2",
                        PartLabel::First => "1.",
                        PartLabel::Second => "2.",
                    };
                    out.push(format!("{}.{}:{i} {text}", c.piece.voices[vm.voice].stream, m.label));
                }
            }
        }
    }
    out
}

/// The combine fixtures with automatic pairs: the pairs and their names, the refusals, the labels.
#[test]
fn the_combine_fixtures_combine_as_written() {
    // Per fixture: (name, short name) of each pair, the refusals' codes, the labels.
    type Want = (&'static [(&'static str, &'static str)], &'static [&'static str], &'static [&'static str]);
    let expect: BTreeMap<&str, Want> = BTreeMap::from([
        ("combine-unison", (&[("Flutes 1.2", "Fl. 1.2")][..], &[][..], &["fla.1:0 a2", "fla.4:0 a2"][..])),
        ("combine-solo", (&[("Oboes 1.2", "Ob. 1.2")], &[], &["oba.1:0 1.", "obb.3:0 2.", "obb.6:0 2.", "oba.7:0 1."])),
        ("combine-apart", (&[("Clarinets 1.2", "Cl. 1.2")], &[], &[])),
        ("combine-crossed-sign", (&[("Oboes 1.2", "Ob. 1.2")], &[], &[])),
        ("combine-swell", (&[("Oboes 1.2", "Ob. 1.2")], &[], &[])),
        ("combine-chatter", (&[("Horns 1.2", "Hn. 1.2")], &[], &["hna.2:0 1.", "hna.3:0 a2"])),
        ("combine-ties-slurs", (&[("Trumpets 1.2", "Tpt. 1.2")], &[], &["tpa.1:0 a2", "tpa.3:0 1.", "tpb.4:1 2.", "tpa.5:0 a2"])),
        ("combine-tuplets", (&[("Flutes 1.2", "Fl. 1.2")], &[], &["fla.1:0 a2", "fla.3:3 a2", "fla.4:0 1.", "fla.5:0 a2"])),
        ("combine-grace", (&[("Oboes 1.2", "Ob. 1.2")], &[], &["oba.1:1 a2", "oba.3:1 a2"])),
        (
            "combine-marks",
            (
                &[("Bassoons 1.2", "Bn. 1.2")],
                &[],
                &["bna.2:0 a2", "bna.3:0 1.", "bnb.4:0 2.", "bna.5:1 a2", "bna.6:0 1.", "bna.7:0 a2"],
            ),
        ),
        ("combine-ineligible", (&[("Trumpets 1.2", "Tpt. 1.2")], &["combine.clef", "combine.polyphony"], &["tpa.2:0 a2"])),
        (
            "combine-names",
            (&[("Horns in F 1.2", "Hn. 1.2"), ("Trumpets I.II", "Tpt. I.II"), ("Clarinets in A 1.2", "Cl. 1, Bcl.")], &[], &["hna.2:0 a2"]),
        ),
        ("combine-groups", (&[("Horns 1.2", "Hn. 1.2"), ("Trumpets 1.2", "Tpt. 1.2")], &["combine.group", "combine.group"], &["hna.2:0 a2"])),
        ("combine-mixed-bar", (&[("Flutes 1.2", "Fl. 1.2")], &[], &["fla.2:0 1.", "fla.2:1 a2", "fla.3:0 a2"])),
    ]);
    for (name, _, piece) in combine_fixtures() {
        let (pairs, codes, labels_want) = expect[name.as_str()];
        let out = combine::apply(&piece, &auto());
        let names: Vec<(&str, &str)> =
            out.pairs.iter().map(|p| (p.name.as_deref().unwrap_or(""), p.short.as_deref().unwrap_or(""))).collect();
        assert_eq!(names, pairs, "{name}");
        assert_eq!(out.warnings.iter().map(|w| w.code).collect::<Vec<_>>(), codes, "{name}");
        assert_eq!(labels(&out), labels_want, "{name}");
        assert!(out.pairs.iter().all(|p| p.auto), "{name}");
    }
}

/// The mixed bar: one voice ("1.", then "a2"), then two voices for the last beamed beat.
#[test]
fn one_bar_holds_one_voice_and_two() {
    let (_, _, piece) = combine_fixtures().into_iter().find(|f| f.0 == "combine-mixed-bar").unwrap();
    let out = combine::apply(&piece, &auto());
    let m = &out.piece.measures[1];
    let subs = |v: usize| m.voices[v].events.iter().map(|e| e.sub).collect::<Vec<_>>();
    assert_eq!((subs(0), subs(1)), (vec![0, 0, 0, 1, 1], vec![0, 0, 0, 2, 2]));
    assert!(m.voices[1].events[..3].iter().all(|e| e.kind == EventKind::Spacer));
    let t = out.pairs[0].time;
    // Bar 1 rests, bar 2 has a quarter alone, a half in unison and a quarter apart, bar 3 unison.
    let q = |n: i128| Frac::new(n, 4).unwrap();
    assert_eq!((t.rest, t.solo, t.unison, t.apart), (q(4), q(1), q(6), q(1)));
}

/// An explicit pair with its own names, and a stream that is a bar prefix: the tie and slur
/// fixture's trumpets named `tpa` and `tpb`.
#[test]
fn explicit_pairs_are_named_by_bar_prefix() {
    let (_, _, piece) = combine_fixtures().into_iter().find(|f| f.0 == "combine-ties-slurs").unwrap();
    let pair = |a: &str, b: &str| PairSpec { streams: [a.into(), b.into()], name: Some("Trumpets".into()), short: None };
    let out = combine::apply(&piece, &Spec { pairs: vec![pair("tpa", "tpb")], ..Spec::default() });
    assert_eq!(out.pairs.len(), 1);
    assert_eq!(out.piece.staves[0].name.as_deref(), Some("Trumpets"));
    assert_eq!(out.piece.staves[0].short_name.as_deref(), Some("Tpt. 1, Tpt. 2"));
    let out = combine::apply(&piece, &Spec { pairs: vec![pair("trumpetOne", "trumpetTwo")], ..Spec::default() });
    assert_eq!(out.warnings.iter().map(|w| w.code).collect::<Vec<_>>(), ["combine.stream"]);
    assert_eq!(out.piece, piece);
}

/// A pair left on two staves has one warning (the UI counts them), also when it is listed and
/// found by name: the bassoons of the ineligible fixture, `{"combine":{"pairs":[bna, bnb]}}`.
#[test]
fn a_refused_explicit_pair_found_by_name_warns_once() {
    let (_, _, piece) = combine_fixtures().into_iter().find(|f| f.0 == "combine-ineligible").unwrap();
    let pair = PairSpec { streams: ["bna".into(), "bnb".into()], name: None, short: None };
    let out = combine::apply(&piece, &Spec { pairs: vec![pair], ..auto() });
    let warned: Vec<(&str, Option<&str>)> = out.warnings.iter().map(|w| (w.code, w.at.as_deref())).collect();
    assert_eq!(warned.iter().filter(|(code, _)| *code == "combine.clef").count(), 1, "{warned:?}");
    assert_eq!(warned.len(), combine::apply(&piece, &auto()).warnings.len(), "{warned:?}");
    assert_eq!(out.pairs.iter().map(|p| p.name.as_deref()).collect::<Vec<_>>(), [Some("Trumpets 1.2")]);
}


// ------------------------------------------------------------------------------------------
// Engraved
// ------------------------------------------------------------------------------------------

fn engrave(piece: &Piece, opts: &Options) -> Engraving {
    layout::layout(piece, &notation::notate(piece), DEFAULT_FONT.font(), opts)
}

fn systems(eng: &Engraving) -> impl Iterator<Item = &System> {
    eng.pages.iter().flat_map(|p| p.systems.iter())
}

/// The views a combined piece is engraved in: pages, the strip, pages with every resting staff
/// hidden.
fn views() -> [(&'static str, Options); 3] {
    [
        ("paged", Options::default()),
        ("endless", Options::endless()),
        ("paged, hiding", Options { hide_empty: HideEmpty::All, ..Options::default() }),
    ]
}

/// The part labels a combined piece asks for, by element id.
fn wanted_labels(piece: &Piece) -> HashMap<String, PartLabel> {
    let mut out = HashMap::new();
    for m in &piece.measures {
        for vm in &m.voices {
            for e in vm.events.iter().filter(|e| e.part_label.is_some()) {
                out.insert(e.src.id(), e.part_label.unwrap());
            }
        }
    }
    out
}

fn label_text(l: PartLabel) -> &'static str {
    match l {
        PartLabel::ADue => "a2",
        PartLabel::First => "1.",
        PartLabel::Second => "2.",
    }
}

/// Every label item of an engraving: (element id, text, item).
fn drawn_labels(eng: &Engraving) -> Vec<(String, String, &Item)> {
    let mut out = Vec::new();
    for sys in systems(eng) {
        for it in &sys.items {
            let Target::Event { element, part: EventPart::Label } = it.addr.target else { continue };
            let Shape::Text { text, .. } = &it.shape else { panic!("a label that is no text: {it:?}") };
            out.push((eng.elements[element as usize].id.clone(), text.clone(), it));
        }
    }
    out
}

/// The combine fixtures with automatic pairs and every fixture with every neighbouring pair, in
/// each view: the scene checks pass (`label.overlap` among them); every label is drawn once, as
/// derived bold text on its event's staff, above the staff; no item stands on a merged staff.
#[test]
fn combined_pieces_engrave_cleanly_with_each_label_once() {
    let font = DEFAULT_FONT.font();
    let mut inputs: Vec<(String, Piece, Spec)> =
        combine_fixtures().into_iter().map(|(name, _, piece)| (name, piece, auto())).collect();
    inputs.extend(all_fixtures().into_iter().map(|(name, piece)| {
        let spec = every_neighbour(&piece);
        (name, piece, spec)
    }));
    let (mut failures, mut labels, mut engraved) = (Vec::new(), 0, 0);
    for (name, piece, spec) in inputs {
        let out = combine::apply(&piece, &spec);
        if out.pairs.is_empty() {
            continue;
        }
        let want = wanted_labels(&out.piece);
        let merged: Vec<u16> = (0..out.piece.staves.len()).filter(|&s| out.piece.staves[s].merged_into.is_some()).map(|s| s as u16).collect();
        for (view, opts) in views() {
            engraved += 1;
            let eng = engrave(&out.piece, &opts);
            for f in check(&eng, font) {
                failures.push(format!("{name} ({view}): {f}"));
            }
            let drawn = drawn_labels(&eng);
            let mut seen: HashMap<&str, usize> = HashMap::new();
            for (id, text, it) in &drawn {
                *seen.entry(id.as_str()).or_default() += 1;
                let ok = it.addr.derived
                    && it.role == Role::Text
                    && matches!(it.shape, Shape::Text { style: ariolos_engrave::scene::TextStyle::Bold, .. })
                    && want.get(id).is_some_and(|&l| label_text(l) == text);
                if !ok {
                    failures.push(format!("{name} ({view}): label {text:?} at {id} {it:?}"));
                }
                // Above its staff: the label's ink ends above the staff's top line.
                let sys = systems(&eng).find(|s| s.items.iter().any(|x| std::ptr::eq(x, *it))).unwrap();
                let top = it.staff.and_then(|st| sys.top_of(usize::from(st))).unwrap();
                let b = ariolos_engrave::dump::item_bounds(&it.shape, font);
                if b.y1 > top {
                    failures.push(format!("{name} ({view}): label at {id} reaches {:.2} below its staff's top {top:.2}", b.y1));
                }
            }
            for id in want.keys() {
                if seen.get(id.as_str()) != Some(&1) {
                    failures.push(format!("{name} ({view}): label of {id} drawn {:?} times", seen.get(id.as_str())));
                }
            }
            labels += drawn.len();
            for sys in systems(&eng) {
                for it in &sys.items {
                    if it.staff.is_some_and(|s| merged.contains(&s)) {
                        failures.push(format!("{name} ({view}): {:?} on merged staff {:?}", it.role, it.staff));
                    }
                }
                if merged.iter().any(|s| sys.staves.contains(s)) || sys.staves.is_empty() {
                    failures.push(format!("{name} ({view}): system shows staves {:?}", sys.staves));
                }
            }
        }
    }
    assert!(engraved > 60 && labels > 100, "{engraved} engravings, {labels} labels");
    failures.truncate(30);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn with(display: Display) -> Request {
    Request { display: Some(display), ..Request::default() }
}

fn combining() -> Request {
    with(Display { combine: Some(auto()), ..Display::default() })
}

/// Anchors by address: `(line, col, end_col)`.
type Anchors = HashMap<String, (u32, u32, u32)>;

/// What the score view gets: the anchors and the measure boxes' `(k, n)` in reading order.
fn app_view(src: &str, req: &Request) -> (Anchors, Vec<(usize, usize)>) {
    let e = app::engrave(src, req).unwrap();
    let lines = Lines::new(src);
    let mut anchors = HashMap::new();
    let mut boxes = Vec::new();
    for p in 0..e.engraving.pages.len() {
        for a in e.anchors(p, &lines) {
            anchors.insert(a.addr, (a.line, a.col, a.end_col));
        }
        boxes.extend(e.measures(p).iter().map(|m| (m.k, m.n)));
    }
    (anchors, boxes)
}

/// The score view of the combine fixtures: every printed head and rest of the combined piece is
/// anchored at its own token (the position it has without combining), labels have no anchor, and
/// the measure boxes keep their `k` and `n`.
#[test]
fn survivors_keep_their_anchors_and_measures_their_numbers() {
    let mut anchored = 0;
    for (name, src, piece) in combine_fixtures() {
        let (plain, plain_boxes) = app_view(&src, &with(Display::default()));
        let (comb, comb_boxes) = app_view(&src, &combining());
        assert_eq!(comb_boxes, plain_boxes, "{name}");
        for (addr, pos) in &comb {
            assert!(!addr.ends_with("/label"), "{name}: {addr}");
            assert_eq!(plain.get(addr), Some(pos), "{name}: {addr}");
        }
        let out = combine::apply(&piece, &auto());
        for m in &out.piece.measures {
            for vm in &m.voices {
                for e in &vm.events {
                    let want = match &e.kind {
                        EventKind::Chord(heads) => (0..heads.len()).map(|k| format!("n:{}/h{k}", e.src.id())).collect(),
                        EventKind::Rest => vec![format!("n:{}", e.src.id())],
                        _ => Vec::new(),
                    };
                    for a in want {
                        assert!(comb.contains_key(&a), "{name}: {a} has no anchor");
                        anchored += 1;
                    }
                }
            }
        }
    }
    assert!(anchored > 150, "{anchored}");
}

/// The stem direction of an element: up when its stem ends above its head.
fn stem_up(eng: &Engraving, id: &str) -> Option<bool> {
    let element = eng.elements.iter().position(|e| e.id == id)? as u32;
    systems(eng).flat_map(|s| s.items.iter()).find_map(|it| match (it.role, it.element, &it.shape) {
        (Role::Stem, Some(e), Shape::Line { y0, y1, .. }) if e == element => {
            let head = systems(eng).flat_map(|s| s.items.iter()).find(|h| h.role == Role::NoteHead && h.element == Some(e))?;
            let hb = ariolos_engrave::dump::item_bounds(&head.shape, DEFAULT_FONT.font());
            Some(y0.min(*y1) < hb.y0 - 0.5)
        }
        _ => None,
    })
}

/// The mixed bar: "1." over the first quarter, "a2" over the unison half, then the last beamed
/// beat in two voices, stems up for the first player and down for the second; clean.
#[test]
fn one_bar_engraves_one_voice_and_two() {
    let (_, _, piece) = combine_fixtures().into_iter().find(|f| f.0 == "combine-mixed-bar").unwrap();
    let out = combine::apply(&piece, &auto());
    let eng = engrave(&out.piece, &Options::default());
    assert!(check(&eng, DEFAULT_FONT.font()).is_empty(), "{:?}", check(&eng, DEFAULT_FONT.font()));
    let labels = drawn_labels(&eng);
    let mut bar2: Vec<(f32, &str)> = labels
        .iter()
        .filter(|(id, ..)| id.starts_with("fla.2:"))
        .map(|(_, t, it)| (ariolos_engrave::dump::item_bounds(&it.shape, DEFAULT_FONT.font()).x0, t.as_str()))
        .collect();
    bar2.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(bar2.iter().map(|l| l.1).collect::<Vec<_>>(), ["1.", "a2"]);
    // One voice for three beats: the second player's events there are spacers, drawn nowhere.
    let drawn = |id: &str| systems(&eng).flat_map(|s| s.items.iter()).any(|it| it.element.is_some_and(|e| eng.elements[e as usize].id == id));
    assert!(drawn("fla.2:0") && drawn("fla.2:1") && drawn("fla.2:2"));
    assert!(!drawn("flb.2:0") && !drawn("flb.2:1") && !drawn("flb.2:2"));
    assert_eq!((stem_up(&eng, "fla.2:3"), stem_up(&eng, "flb.2:3")), (Some(true), Some(false)));
    assert_eq!((stem_up(&eng, "fla.2:4"), stem_up(&eng, "flb.2:4")), (Some(true), Some(false)));
}

/// A strict score of named staves, each a list of bars, with the given header line per staff.
fn score(staves: &[(&str, &str, Vec<String>)]) -> (String, Piece) {
    let mut src = String::from("\\version \"2.26.0\"\n\\language \"english\"\n\\header { tagline = ##f }\n");
    for (stream, _, bars) in staves {
        for (k, b) in bars.iter().enumerate() {
            src.push_str(&format!("{stream}.{} = {{ {b} }}\n", k + 1));
        }
    }
    for (stream, _, bars) in staves {
        let refs: String = (1..=bars.len()).map(|k| format!("\\{stream}.{k} | ")).collect();
        src.push_str(&format!("{stream}Part = {{ \\clef treble \\key c \\major \\time 4/4 {refs}\\bar \"|.\" }}\n"));
    }
    let body: String = staves
        .iter()
        .map(|(stream, name, _)| format!("\\new Staff \\with {{ instrumentName = \"{name}\" midiInstrument = \"flute\" }} \\{stream}Part\n"))
        .collect();
    src.push_str(&format!("\\score {{ << {body} >> \\layout {{}} \\midi {{}} }}\n"));
    let piece = front::build(&src).unwrap_or_else(|e| panic!("{e}\n{src}")).0;
    (src, piece)
}

/// With hiding, the combined staff (staff 0, carrying staff 1) is shown in a system exactly when
/// one of the two players plays in it: the first alone in bars 1-16, nobody in 17-40, the
/// second alone in 41-56; a violin plays throughout.
#[test]
fn with_hiding_a_combined_staff_rests_only_when_both_players_do() {
    let n = 56;
    let bar = |on: bool| if on { "c''4 d''4 e''4 f''4".to_string() } else { "R1".to_string() };
    let a: Vec<String> = (1..=n).map(|k| bar(k <= 16)).collect();
    let b: Vec<String> = (1..=n).map(|k| bar(k > 40)).collect();
    let v: Vec<String> = (1..=n).map(|_| "g'2 a'2".to_string()).collect();
    let (_, piece) = score(&[("fla", "Flute 1", a), ("flb", "Flute 2", b), ("vn", "Violin", v)]);
    let out = combine::apply(&piece, &auto());
    assert_eq!(out.pairs.len(), 1);
    let plays = |k: usize| !(16..40).contains(&k);
    for mode in [HideEmpty::All, HideEmpty::AfterFirst] {
        let eng = engrave(&out.piece, &Options { hide_empty: mode, ..Options::default() });
        assert!(check(&eng, DEFAULT_FONT.font()).is_empty(), "{mode:?}");
        let (mut hidden, mut shown) = (0, 0);
        for (i, sys) in systems(&eng).enumerate() {
            let list: Vec<u16> = if sys.staves.is_empty() { vec![0, 1, 2] } else { sys.staves.clone() };
            assert!(!list.contains(&1), "{mode:?} system {i}: {list:?}");
            let busy = (sys.first_measure..=sys.last_measure).any(plays) || (mode == HideEmpty::AfterFirst && i == 0);
            assert_eq!(list.contains(&0), busy, "{mode:?} system {i} (bars {}-{})", sys.first_measure + 1, sys.last_measure + 1);
            if busy {
                shown += 1;
            } else {
                hidden += 1;
            }
        }
        assert!(hidden > 0 && shown > 1, "{mode:?}: {hidden} hidden, {shown} shown");
    }
}

/// The hairpins of an engraving, as their pairs of lines.
fn hairpins(eng: &Engraving) -> usize {
    systems(eng).flat_map(|s| s.items.iter()).filter(|it| it.role == Role::Hairpin).count() / 2
}

/// The spelled-out crescendos and diminuendos of an engraving: their words.
fn span_words(eng: &Engraving) -> usize {
    systems(eng)
        .flat_map(|s| s.items.iter())
        .filter(|it| it.role == Role::Dynamic && matches!(&it.shape, Shape::Text { text, .. } if text.ends_with("cresc.") || text.ends_with("dim.")))
        .count()
}

/// Two players apart (different pitches) with a hairpin or spelled-out diminuendo each: drawn once
/// when kind, start and end are equal, however each ends (`\!`, a dynamic, the next spanner), and
/// then before a dynamic drawn there; twice when the ends differ; uncombined, each staff has its
/// own.
#[test]
fn equal_hairpins_of_two_players_are_drawn_once() {
    let font = DEFAULT_FONT.font();
    let engraved = |a: &str, b: &str| {
        let (_, piece) = score(&[("fla", "Flute 1", vec![a.to_string()]), ("flb", "Flute 2", vec![b.to_string()])]);
        let out = combine::apply(&piece, &auto());
        assert_eq!(out.pairs.len(), 1);
        let comb = engrave(&out.piece, &Options::default());
        assert!(check(&comb, font).is_empty(), "{a} / {b}: {:?}", check(&comb, font));
        (engrave(&piece, &Options::default()), comb)
    };
    let pair = |a: &str, b: &str| {
        let (plain, comb) = engraved(a, b);
        (hairpins(&plain), hairpins(&comb))
    };
    assert_eq!(pair("c''4\\< d''4 e''4 f''4\\!", "a'4\\< b'4 c''4 d''4\\!"), (2, 1));
    assert_eq!(pair("c''4\\p\\< d''4 e''4 f''4\\f", "a'4\\p\\< b'4 c''4 d''4\\f"), (2, 1));
    assert_eq!(pair("c''4\\> d''4 e''4 f''4\\!", "a'4\\< b'4 c''4 d''4\\!"), (2, 2));
    assert_eq!(pair("c''4\\< d''4 e''4 f''4\\!", "a'4\\< b'4\\! c''4 d''4"), (2, 2));
    // One player ends with `\!`, the other with a dynamic or the next hairpin: one crescendo,
    // ending before that dynamic or hairpin. Either player first.
    for (a, b) in [
        ("c''4\\< d''4 e''4 f''4\\!", "a'4\\< b'4 c''4 d''4\\p"),
        ("c''4\\< d''4 e''4 f''4\\p", "a'4\\< b'4 c''4 d''4\\!"),
        ("c''4\\< d''4 e''4\\! f''4", "a'4\\< b'4 c''4\\> d''4\\!"),
        ("c''4\\< d''4 e''4\\> f''4\\!", "a'4\\< b'4 c''4\\! d''4"),
    ] {
        let (_, comb) = engraved(a, b);
        let bounds = |it: &Item| ariolos_engrave::dump::item_bounds(&it.shape, font);
        let items: Vec<&Item> = systems(&comb).flat_map(|s| s.items.iter()).collect();
        let mut pins: Vec<(f32, f32)> = items.iter().filter(|it| it.role == Role::Hairpin).map(|it| (bounds(it).x0, bounds(it).x1)).collect();
        pins.sort_by(|p, q| p.0.total_cmp(&q.0));
        let first = pins[0].0;
        let crescendo: Vec<f32> = pins.iter().filter(|p| (p.0 - first).abs() < 0.01).map(|p| p.1).collect();
        assert_eq!(crescendo.len(), 2, "{a} / {b}: one crescendo, two lines: {pins:?}");
        let crescendo_end = crescendo.iter().copied().fold(f32::MIN, f32::max);
        let next = items
            .iter()
            .filter(|it| it.role == Role::Dynamic)
            .map(|it| bounds(it).x0)
            .chain(pins.iter().filter(|p| p.0 > first + 0.01).map(|p| p.0))
            .fold(f32::MAX, f32::min);
        assert!(next < f32::MAX, "{a} / {b}: nothing after the crescendo");
        assert!(crescendo_end < next, "{a} / {b}: the crescendo ends at {crescendo_end}, the next mark starts at {next}");
    }
    // The same for spelled-out diminuendos: one "dim." and its dashes.
    let words = |a: &str, b: &str| {
        let (plain, comb) = engraved(a, b);
        (span_words(&plain), span_words(&comb))
    };
    assert_eq!(words("c''4\\dim d''4 e''4 f''4\\!", "a'4\\dim b'4 c''4 d''4\\p"), (2, 1));
    assert_eq!(words("c''4\\dim d''4 e''4 f''4\\!", "a'4\\dim b'4 c''4 d''4\\!"), (2, 1));
    assert_eq!(words("c''4\\dim d''4 e''4 f''4\\!", "a'4\\dim b'4 c''4\\! d''4"), (2, 2));
}

/// Equal dynamics of the two players at one moment are drawn once; a hairpin of the player whose
/// dynamic was not drawn starts after the drawn one (its stand-in), never under it. Either
/// player first.
#[test]
fn a_hairpin_starts_after_the_equal_dynamic_drawn_for_it() {
    let font = DEFAULT_FONT.font();
    for (a, b) in [(["d''1\\f", "e''1"], ["c''1\\f\\<", "d''1\\ff"]), (["d''1\\f\\<", "e''1\\ff"], ["c''1\\f", "d''1"])] {
        let bars = |x: [&str; 2]| x.iter().map(|s| s.to_string()).collect::<Vec<String>>();
        let (_, piece) = score(&[("fla", "Flute 1", bars(a)), ("flb", "Flute 2", bars(b))]);
        let out = combine::apply(&piece, &auto());
        assert_eq!(out.pairs.len(), 1);
        let eng = engrave(&out.piece, &Options::default());
        assert!(check(&eng, font).is_empty(), "{a:?} / {b:?}: {:?}", check(&eng, font));
        let sys = systems(&eng).next().unwrap();
        let bounds = |it: &Item| ariolos_engrave::dump::item_bounds(&it.shape, font);
        let fs: Vec<_> = sys.items.iter().filter(|it| it.role == Role::Dynamic && it.addr.target != Target::None).map(bounds).filter(|b| b.x0 < sys.measure_x[0].1).collect();
        assert_eq!(fs.len(), 1, "{a:?} / {b:?}: one f, {fs:?}");
        let x0 = sys
            .items
            .iter()
            .filter_map(|it| match it.shape {
                Shape::Line { x0, x1, .. } if it.role == Role::Hairpin => Some(x0.min(x1)),
                _ => None,
            })
            .fold(f32::MAX, f32::min);
        assert!(x0 >= fs[0].x1 + 0.6 - 1e-3, "{a:?} / {b:?}: the hairpin starts at {x0:.3}, the f ends at {:.3}", fs[0].x1);
    }
}

/// Part labels get rods like other texts: a label with two texts after it in one measure
/// keeps the next text at least the label's width away, so the three stand in one row.
#[test]
fn a_part_label_gets_a_rod_like_a_text() {
    use ariolos_engrave::scene::{TextAnchor, TextStyle};
    let font = DEFAULT_FONT.font();
    let (_, piece) = score(&[
        ("fla", "Flute 1", vec!["c''8 d''8^\"dolce\" e''8^\"cantabile\" f''8 g''2".into()]),
        ("flb", "Flute 2", vec!["R1".into()]),
    ]);
    let out = combine::apply(&piece, &auto());
    let labels: Vec<Option<PartLabel>> = out.piece.measures[0].voices.iter().flat_map(|vm| vm.events.iter().map(|e| e.part_label)).flatten().map(Some).collect();
    assert_eq!(labels, [Some(PartLabel::First)]);
    let rods = |p: &Piece| {
        let notated = notation::notate(p);
        let cols = layout::columns::measure_columns(p, 0, &notated.measures[0], font);
        layout::marks::lane_rods(p, 0, &cols, f32::INFINITY, font)
    };
    // Without the label, two texts: one rod, from the first to the second.
    let plain = rods(&piece);
    assert!(plain.len() == 1 && (plain[0].0, plain[0].1) == (1, 2), "{plain:?}");
    let shape = Shape::Text { text: "1.".into(), x: 0.0, y: 0.0, size: 2.2, style: TextStyle::Bold, anchor: TextAnchor::Start };
    let width = ariolos_engrave::dump::item_bounds(&shape, font).x1;
    let with_label = rods(&out.piece);
    assert!(with_label.iter().any(|&(a, b, d)| (a, b) == (0, 1) && d >= width), "{with_label:?}, label {width}");
    assert!(with_label.iter().any(|&(a, b, _)| (a, b) == (1, 2)), "{with_label:?}");
}

/// The dynamic glyphs of an engraving.
fn dynamics(eng: &Engraving) -> Vec<u32> {
    systems(eng)
        .flat_map(|s| s.items.iter())
        .filter(|it| it.role == Role::Dynamic)
        .filter_map(|it| match it.shape {
            Shape::Glyph { code, .. } => Some(code),
            _ => None,
        })
        .collect()
}

/// Equal dynamics of the two players at one moment are drawn once on a combined staff, also where
/// their heads stand a head apart (a second, crossed voices); different ones both.
#[test]
fn equal_dynamics_of_two_players_are_drawn_once_where_their_heads_stand_apart() {
    let font = DEFAULT_FONT.font();
    let glyph = |s: &str| ariolos_engrave::layout::marks::dynamic_glyph(s).unwrap();
    for (a, b, want, uncombined) in [
        // A second: the heads stand side by side.
        ("d''4\\f\\< e''4 f''4 g''4\\ff", "c''4\\f\\< d''4 e''4 f''4\\ff", vec!["f", "ff"], 4),
        // Crossed voices.
        ("gs'4\\p\\< b'4 ds''4 gs''4\\f", "ds''4\\p\\< b'4 gs'4 ds'4\\f", vec!["p", "f"], 4),
        // Different dynamics stay.
        ("d''4\\f e''4 f''4 g''4", "c''4\\p d''4 e''4 f''4", vec!["f", "p"], 2),
    ] {
        let (_, piece) = score(&[("fla", "Flute 1", vec![a.to_string()]), ("flb", "Flute 2", vec![b.to_string()])]);
        let out = combine::apply(&piece, &auto());
        assert_eq!(out.pairs.len(), 1);
        let comb = engrave(&out.piece, &Options::default());
        assert!(check(&comb, font).is_empty(), "{a} / {b}: {:?}", check(&comb, font));
        let mut got = dynamics(&comb);
        got.sort_unstable();
        let mut want: Vec<u32> = want.iter().map(|s| glyph(s)).collect();
        want.sort_unstable();
        assert_eq!(got, want, "{a} / {b}");
        assert_eq!(dynamics(&engrave(&piece, &Options::default())).len(), uncombined, "{a} / {b} uncombined");
        assert!(hairpins(&comb) <= 1, "{a} / {b}");
    }
}

/// A crescendo apart that a unison note closes with a dynamic:
/// the unison is one voice with "a2" on it, the hidden twin is drawn nowhere, and the two
/// players' equal crescendo is drawn once, ending before the dynamic, whichever player is
/// listed first. Clean.
#[test]
fn a_unison_dynamic_closing_two_crescendos_prints_one_voice_and_one_hairpin() {
    let font = DEFAULT_FONT.font();
    for (end, dynamic) in [("->\\ff", "ff"), ("\\ff\\>", "ff"), ("\\!\\p", "p")] {
        let (_, piece) = score(&[
            ("fla", "Flute 1", vec!["r2 e''2\\f\\<".into(), format!("g''2{end} a''2")]),
            ("flb", "Flute 2", vec!["r2 c''2\\f\\<".into(), format!("g''2{end} a''2")]),
        ]);
        let spec = |a: &str, b: &str| Spec { pairs: vec![PairSpec { streams: [a.into(), b.into()], name: None, short: None }], ..Spec::default() };
        for (spec, shown, hidden) in [(auto(), "fla", "flb"), (spec("flb", "fla"), "flb", "fla")] {
            let out = combine::apply(&piece, &spec);
            assert_eq!(out.pairs.len(), 1, "{end}");
            let eng = engrave(&out.piece, &Options::default());
            assert!(check(&eng, font).is_empty(), "{end} {shown}: {:?}", check(&eng, font));
            let labels: Vec<(String, String)> = drawn_labels(&eng).into_iter().map(|(id, t, _)| (id, t)).collect();
            assert_eq!(labels, [(format!("{shown}.2:0"), "a2".to_string())], "{end} {shown}");
            let id_of = |it: &Item| it.element.map(|e| eng.elements[e as usize].id.clone());
            let items: Vec<&Item> = systems(&eng).flat_map(|s| s.items.iter()).collect();
            assert!(!items.iter().any(|it| id_of(it).is_some_and(|id| id.starts_with(&format!("{hidden}.2:")))), "{end} {shown}");
            // One crescendo, ending before the dynamic on the downbeat.
            let bounds = |it: &Item| ariolos_engrave::dump::item_bounds(&it.shape, font);
            let at_downbeat = |it: &&&Item| it.role == Role::Dynamic && id_of(it).as_deref() == Some(&format!("{shown}.2:0"));
            let dyn_left = items.iter().filter(at_downbeat).map(|it| bounds(it).x0).fold(f32::MAX, f32::min);
            assert!(dyn_left < f32::MAX, "{end} {shown}: no {dynamic} on the downbeat");
            let pins: Vec<f32> = items.iter().filter(|it| it.role == Role::Hairpin && bounds(it).x0 < dyn_left).map(|it| bounds(it).x1).collect();
            assert_eq!(pins.len(), 2, "{end} {shown}: one crescendo, two lines");
            let pin_end = pins.iter().copied().fold(f32::MIN, f32::max);
            assert!(pin_end < dyn_left - 0.3, "{end} {shown}: the crescendo ends at {pin_end}, the {dynamic} starts at {dyn_left}");
        }
    }
}

/// The display setting: a spec that combines nothing engraves the plain pages and echoes an empty
/// list; automatic pairs echo the pairs applied, with their names as drawn.
#[test]
fn the_reply_echoes_the_pairs_applied() {
    let (_, src, _) = combine_fixtures().into_iter().find(|f| f.0 == "combine-names").unwrap();
    let parse = |r: String| serde_json::from_str::<serde_json::Value>(&r).unwrap();
    let plain = parse(app::reply(&src, &with(Display::default())).unwrap());
    let none = parse(app::reply(&src, &with(Display { combine: Some(Spec::default()), ..Display::default() })).unwrap());
    assert_eq!(none["pages"], plain["pages"]);
    assert_eq!(none["display"]["combined"], serde_json::json!([]));
    assert!(plain["display"].get("combined").is_none());
    let comb = parse(app::reply(&src, &combining()).unwrap());
    let names: Vec<(String, String)> = comb["display"]["combined"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["name"].as_str().unwrap().to_string(), p["short"].as_str().unwrap().to_string()))
        .collect();
    let out = combine::apply(&front::build(&src).unwrap().0, &auto());
    let want: Vec<(String, String)> = out.pairs.iter().map(|p| (p.name.clone().unwrap(), p.short.clone().unwrap())).collect();
    assert_eq!(names, want);
    // The shown staves' names are derived, the merged staves have none.
    let svg = comb["pages"][0]["svg"].as_str().unwrap();
    for p in &out.pairs {
        let [a, b] = p.staves;
        let name = p.name.as_deref().unwrap();
        assert!(svg.contains(&format!("data-a=\"s:{a}/name\" data-derived=\"1\" aria-label=\"{name}\"")), "{name}");
        assert!(!svg.contains(&format!("data-a=\"s:{b}/name\"")), "{name}");
    }
    assert!(plain["pages"][0]["svg"].as_str().unwrap().contains("data-a=\"s:0/name\" aria-label=\"Horn in F 1\""));
}

/// Names as drawn: an explicit pair's name is trimmed, and a blank one is none, on the page and in
/// the echo alike.
#[test]
fn the_echo_names_a_pair_as_drawn() {
    let (_, src, _) = combine_fixtures().into_iter().find(|f| f.0 == "combine-mixed-bar").unwrap();
    let pair = |name: &str, short: &str| {
        let spec = Spec {
            pairs: vec![PairSpec { streams: ["fla".into(), "flb".into()], name: Some(name.into()), short: Some(short.into()) }],
            ..Spec::default()
        };
        let reply: serde_json::Value = serde_json::from_str(&app::reply(&src, &with(Display { combine: Some(spec), ..Display::default() })).unwrap()).unwrap();
        let svg = reply["pages"][0]["svg"].as_str().unwrap().to_string();
        (reply["display"]["combined"][0].clone(), svg)
    };
    let (echo, svg) = pair(" Flutes ", " Fl. ");
    assert_eq!((&echo["name"], &echo["short"]), (&serde_json::json!("Flutes"), &serde_json::json!("Fl.")));
    assert!(svg.contains("data-a=\"s:0/name\" data-derived=\"1\" aria-label=\"Flutes\""), "{svg}");
    let (echo, svg) = pair("   ", "\u{a0}");
    assert_eq!((&echo["name"], &echo["short"]), (&serde_json::Value::Null, &serde_json::Value::Null));
    assert!(!svg.contains("data-a=\"s:0/name\""));
}
