//! Hiding resting staves (`layout::visibility`, the display setting `hide_empty`) on the
//! fixtures (`tests/fixtures/m1` to `m4` and `m7`, the `hide-*` fixtures among them) and on
//! generated scores, in the paged view, the endless strip and with fit: nothing printed is lost,
//! a hidden staff rests, braces go together, brackets, connecting bar lines and names follow the
//! shown staves, what stands above the system goes to the top shown staff, measure boxes span the
//! shown staves, and a score without resting staves engraves as with hiding off. The cheapest line
//! breaks stay; the breaks a paged view takes to save a page may change.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::PathBuf;

use ariolos_engrave::app::{self, Display, Engraved, Request};
use ariolos_engrave::checks::check;
use ariolos_engrave::dump::{dump, item_bounds};
use ariolos_engrave::font::Font;
use ariolos_engrave::ir::{EventKind, GroupKind, Mark, Piece};
use ariolos_engrave::layout::fit::Fit;
use ariolos_engrave::layout::paper::Paper;
use ariolos_engrave::layout::visibility::HideEmpty;
use ariolos_engrave::layout::{self, Options, PageSetup, View};
use ariolos_engrave::scene::*;
use ariolos_engrave::source::SourceMap;
use ariolos_engrave::{front, notation, DEFAULT_FONT};

fn font() -> &'static Font {
    DEFAULT_FONT.font()
}

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixture(name: &str) -> Piece {
    let src = std::fs::read_to_string(crate_dir().join("tests/fixtures/m7").join(format!("{name}.ly"))).unwrap();
    front::build(&src).unwrap_or_else(|e| panic!("{name}: {e}")).0
}

/// Every m1 to m4 and m7 fixture the front end builds.
fn fixtures() -> Vec<(String, Piece)> {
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

/// A small deterministic generator (64-bit LCG).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }
}

/// A generated score: single staves, bracketed groups and pianos (braces), each staff playing
/// and resting in runs of bars; some rests carry a dynamic, some rests lie under a hairpin or a
/// slur from the note before them to the next note.
fn generated(seed: u64) -> (String, Piece) {
    let mut r = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15).wrapping_add(7));
    let bars = 16 + r.below(24) as usize;
    let mut src = String::from("\\version \"2.26.0\"\n\\language \"english\"\n\\header { tagline = ##f }\n");
    // (stream, clef, bars)
    let mut streams: Vec<(String, &str, Vec<String>)> = Vec::new();
    let mut tree = String::new();
    let staff_count = 3 + r.below(8) as usize;
    let mut k = 0;
    let name = |k: usize| format!("s{}{}", (b'a' + (k / 26) as u8) as char, (b'a' + (k % 26) as u8) as char);
    let staff = |k: usize, clef: &'static str, named: bool, r: &mut Rng, streams: &mut Vec<(String, &'static str, Vec<String>)>| {
        let stream = name(k);
        let treble = clef == "treble";
        let mut music = Vec::new();
        let mut playing = r.chance(50);
        let mut left = 0;
        let mut open: Option<&str> = None;
        for b in 0..bars {
            if left == 0 {
                playing = !playing;
                left = 1 + r.below(if playing { 8 } else { 20 });
            }
            left -= 1;
            let bar = if playing {
                let close = open.take().unwrap_or_default();
                let next_rests = b + 1 < bars && left == 0;
                let start = if close.is_empty() && next_rests && r.chance(40) {
                    if r.chance(50) {
                        open = Some("\\!");
                        "\\<"
                    } else {
                        open = Some(")");
                        "("
                    }
                } else {
                    ""
                };
                match (close.is_empty() && start.is_empty(), treble) {
                    (true, true) => ["c''4 d''4 e''4 f''4", "g'2 a'2", "e''1", "c''8 d''8 e''8 f''8 g''2"][r.below(4) as usize].to_string(),
                    (true, false) => ["c2 g,2", "f1", "c4 e4 g4 c'4"][r.below(3) as usize].to_string(),
                    (false, true) => format!("e''1{close}{start}"),
                    (false, false) => format!("c1{close}{start}"),
                }
            } else if open.is_none() && r.chance(8) {
                "r1\\p".to_string()
            } else {
                ["R1", "r1", "r2 r2"][r.below(3) as usize].to_string()
            };
            music.push(bar);
        }
        // An unclosed slur or hairpin ends on a last note.
        if let Some(close) = open {
            let last = music.last_mut().unwrap();
            *last = if treble { format!("e''1{close}") } else { format!("c1{close}") };
        }
        let with = if named {
            format!(" \\with {{ instrumentName = \"Staff {k}\" shortInstrumentName = \"S{k}\" midiInstrument = \"violin\" }}")
        } else {
            String::new()
        };
        streams.push((stream.clone(), clef, music));
        format!("\\new Staff{with} \\{stream}\n")
    };
    let mut groups = 0;
    while k < staff_count {
        match r.below(4) {
            0 if k + 2 <= staff_count => {
                let size = (2 + r.below(3) as usize).min(staff_count - k);
                let mut inner = String::new();
                for _ in 0..size {
                    inner.push_str(&staff(k, if r.chance(70) { "treble" } else { "bass" }, true, &mut r, &mut streams));
                    k += 1;
                }
                groups += 1;
                tree.push_str(&format!(
                    "\\new StaffGroup \\with {{ instrumentName = \"Group {groups}\" shortInstrumentName = \"G{groups}\" }} << {inner}>>\n"
                ));
            }
            1 if k + 2 <= staff_count => {
                let upper = staff(k, "treble", false, &mut r, &mut streams);
                let lower = staff(k + 1, "bass", false, &mut r, &mut streams);
                k += 2;
                groups += 1;
                tree.push_str(&format!(
                    "\\new PianoStaff \\with {{ instrumentName = \"Piano {groups}\" shortInstrumentName = \"P{groups}\" midiInstrument = \"acoustic grand\" }} << {upper}{lower}>>\n"
                ));
            }
            _ => {
                tree.push_str(&staff(k, if r.chance(70) { "treble" } else { "bass" }, true, &mut r, &mut streams));
                k += 1;
            }
        }
    }
    for b in 0..bars {
        for (stream, _, music) in &streams {
            src.push_str(&format!("{stream}.{} = {{ {} }}\n", b + 1, music[b]));
        }
    }
    for (stream, clef, _) in &streams {
        let refs: String = (1..=bars).map(|b| format!("\\{stream}.{b} | ")).collect();
        src.push_str(&format!("{stream} = {{ \\clef {clef} \\key c \\major \\time 4/4 {refs}\\bar \"|.\" }}\n"));
    }
    src.push_str(&format!("\\score {{ << {tree}>> \\layout {{}} \\midi {{}} }}\n"));
    let piece = front::build(&src).unwrap_or_else(|e| panic!("seed {seed}: {e}\n{src}")).0;
    (format!("generated/{seed}"), piece)
}

fn generated_pieces() -> Vec<(String, Piece)> {
    (0..24).map(generated).collect()
}

/// The modes with hiding on, each with its counterpart without hiding.
fn modes() -> Vec<(&'static str, Options)> {
    let paged = Options::default();
    let fit = Options { view: View::Pages(Paper::A3.setup()), fit: Some(Fit::default()), warn_overfull_width: true, ..Options::default() };
    vec![
        ("paged after_first", Options { hide_empty: HideEmpty::AfterFirst, ..paged.clone() }),
        ("paged all", Options { hide_empty: HideEmpty::All, ..paged }),
        ("endless after_first", Options { hide_empty: HideEmpty::AfterFirst, ..Options::endless() }),
        ("endless all", Options { hide_empty: HideEmpty::All, ..Options::endless() }),
        ("a3 fit all", Options { hide_empty: HideEmpty::All, ..fit }),
    ]
}

fn systems(eng: &Engraving) -> Vec<&System> {
    eng.pages.iter().flat_map(|p| p.systems.iter()).collect()
}

/// The staves a system shows, by staff number.
fn shown(sys: &System, piece: &Piece) -> Vec<usize> {
    if sys.staves.is_empty() {
        (0..piece.staves.len().max(1)).collect()
    } else {
        sys.staves.iter().map(|&s| usize::from(s)).collect()
    }
}

fn all_items(eng: &Engraving) -> impl Iterator<Item = &Item> {
    eng.pages.iter().flat_map(|p| p.items.iter().chain(p.systems.iter().flat_map(|s| s.items.iter())))
}

/// Items a hidden staff may lose: what a resting staff draws (rests and their dots and ledger
/// lines, clefs, keys, times, bar and staff lines) and what follows the shown staves (names,
/// braces, brackets, the system bar).
fn may_go(role: Role) -> bool {
    matches!(
        role,
        Role::StaffLine
            | Role::BarLine
            | Role::Rest
            | Role::Dot
            | Role::LedgerLine
            | Role::Clef
            | Role::KeySignature
            | Role::TimeSignature
            | Role::InstrumentName
            | Role::Brace
            | Role::Bracket
            | Role::SystemBar
    )
}

/// Element ids of chords (whose dots must stay).
fn chords(piece: &Piece) -> HashSet<String> {
    piece
        .measures
        .iter()
        .flat_map(|m| m.voices.iter())
        .flat_map(|vm| vm.events.iter())
        .filter(|e| matches!(e.kind, EventKind::Chord(_)))
        .map(|e| e.src.id())
        .collect()
}

/// `(address, role)` of every item that must stay, counted.
fn kept(eng: &Engraving, chords: &HashSet<String>, with_derived: bool) -> BTreeMap<(String, String), usize> {
    let mut out = BTreeMap::new();
    for it in all_items(eng) {
        let text = eng.address(&it.addr);
        let chord_dot = it.role == Role::Dot && text.strip_prefix("n:").is_some_and(|id| chords.contains(id));
        if (may_go(it.role) && !chord_dot) || (it.addr.derived && !with_derived) {
            continue;
        }
        *out.entry((format!("{}{text}", if it.addr.derived { "~" } else { "" }), format!("{:?}", it.role))).or_insert(0) += 1;
    }
    out
}

fn breaks(eng: &Engraving) -> Vec<(usize, usize)> {
    systems(eng).iter().map(|s| (s.first_measure, s.last_measure)).collect()
}

/// Staves that print something in measures `first..=last` by the plain reading: a chord, an
/// event with a mark that prints (not a `\!` or a slur's start or end, which print nothing of
/// their own), or a tuplet of notes or rests, of a voice on it.
fn printing(piece: &Piece, first: usize, last: usize) -> BTreeSet<usize> {
    let mut out = BTreeSet::new();
    let prints = |m: &Mark| !matches!(m, Mark::HairpinEnd | Mark::SlurStart { .. } | Mark::SlurEnd);
    for m in piece.measures.iter().take(last + 1).skip(first) {
        for vm in &m.voices {
            let marked = vm.events.iter().any(|e| matches!(e.kind, EventKind::Chord(_)) || e.marks.iter().any(prints));
            let tuplet = vm.tuplets.iter().any(|t| (t.first..=t.last).any(|i| vm.events.get(i).is_some_and(|e| e.kind != EventKind::Spacer)));
            if marked || tuplet {
                out.insert(piece.voices[vm.voice].staff);
            }
        }
    }
    out
}

fn brace_or_bracket(piece: &Piece, a: usize, b: usize) -> bool {
    piece.groups.iter().any(|g| matches!(g.kind, GroupKind::Brace | GroupKind::Bracket) && g.first <= a && b <= g.last)
}

/// Every invariant of a hidden engraving against the same piece engraved without hiding.
fn invariants(name: &str, piece: &Piece, eng: &Engraving, off: &Engraving, mode: HideEmpty, failures: &mut Vec<String>) {
    let f = font();
    let mut fail = |m: String| failures.push(format!("{name}: {m}"));
    // Checks, where they hold without hiding.
    if check(off, f).is_empty() {
        for x in check(eng, f) {
            fail(format!("check: {x}"));
        }
    }
    // Nothing printed is lost: every head as often, every mark and the rest that stays.
    let chords = chords(piece);
    let heads = |e: &Engraving| -> BTreeMap<String, usize> {
        let mut m = BTreeMap::new();
        for it in all_items(e).filter(|i| i.role == Role::NoteHead) {
            *m.entry(e.address(&it.addr)).or_insert(0) += 1;
        }
        m
    };
    if heads(eng) != heads(off) {
        fail("the heads differ from those without hiding".into());
    }
    if breaks(eng) == breaks(off) {
        let (a, b) = (kept(eng, &chords, true), kept(off, &chords, true));
        if a != b {
            let diff: Vec<_> = a.iter().filter(|(k, v)| b.get(*k) != Some(*v)).chain(b.iter().filter(|(k, v)| a.get(*k) != Some(*v))).take(4).collect();
            fail(format!("items differ from those without hiding (same breaks): {diff:?}"));
        }
    } else {
        // Other breaks (shorter systems may need fewer pages): the same things drawn, minus what
        // a line start repeats (accidentals of tied notes, derived items).
        let set = |e: &Engraving| -> BTreeSet<(String, String)> {
            kept(e, &chords, false).into_keys().filter(|(_, role)| role != "Accidental").collect()
        };
        let (a, b) = (set(eng), set(off));
        if a != b {
            let diff: Vec<_> = a.symmetric_difference(&b).take(4).collect();
            fail(format!("items differ from those without hiding: {diff:?}"));
        }
    }
    let lt = f.defaults().staff_line_thickness;
    for (index, sys) in systems(eng).into_iter().enumerate() {
        let list = shown(sys, piece);
        let set: BTreeSet<usize> = list.iter().copied().collect();
        let at = format!("system {index}");
        if sys.staff_tops.len() != list.len() || list.windows(2).any(|w| w[0] >= w[1]) {
            fail(format!("{at}: staves {list:?}, tops {:?}", sys.staff_tops));
            continue;
        }
        if sys.staff_tops.windows(2).any(|w| w[1] <= w[0]) || sys.staff_tops.first() != Some(&0.0) {
            fail(format!("{at}: tops {:?}", sys.staff_tops));
        }
        if !sys.staves.is_empty() && list == (0..piece.staves.len()).collect::<Vec<_>>() {
            fail(format!("{at}: names every staff"));
        }
        if mode == HideEmpty::AfterFirst && index == 0 && !sys.staves.is_empty() {
            fail(format!("{at}: the first system hides staves with after_first"));
        }
        // Items only on shown staves; staff lines exactly on them.
        let lines: BTreeSet<usize> = sys.items.iter().filter(|i| i.role == Role::StaffLine).filter_map(|i| i.staff.map(usize::from)).collect();
        if lines != set {
            fail(format!("{at}: staff lines on {lines:?}, shown {set:?}"));
        }
        if let Some(it) = sys.items.iter().find(|i| i.staff.is_some_and(|s| !set.contains(&usize::from(s)))) {
            fail(format!("{at}: {:?} {} on a hidden staff", it.role, eng.address(&it.addr)));
        }
        // A hidden staff prints nothing here, and braces go together.
        let playing = printing(piece, sys.first_measure, sys.last_measure);
        for s in (0..piece.staves.len()).filter(|s| !set.contains(s)) {
            if playing.contains(&s) {
                fail(format!("{at}: staff {s} is hidden but prints"));
            }
        }
        for g in piece.groups.iter().filter(|g| g.kind == GroupKind::Brace) {
            let n = (g.first..=g.last).filter(|s| set.contains(s)).count();
            if n != 0 && n != g.last - g.first + 1 {
                fail(format!("{at}: brace {}-{} half shown", g.first, g.last));
            }
        }
        // Brackets and braces over their shown staves; none over a single staff.
        for (gi, g) in piece.groups.iter().enumerate() {
            let members: Vec<usize> = (g.first..=g.last).filter(|s| set.contains(s)).collect();
            let delim: Vec<Rect> = sys
                .items
                .iter()
                .filter(|i| matches!(i.role, Role::Bracket | Role::Brace) && i.addr.target == Target::Group { group: gi as u16, part: NamePart::Whole })
                .map(|i| item_bounds(&i.shape, f))
                .collect();
            if g.first == g.last || members.len() < 2 {
                if !delim.is_empty() {
                    fail(format!("{at}: group {gi} has a delimiter over {} shown staves", members.len()));
                }
                continue;
            }
            let Some(span) = delim.iter().copied().reduce(|a, b| a.union(&b)) else {
                fail(format!("{at}: group {gi} has no delimiter"));
                continue;
            };
            let top = sys.top_of(members[0]).unwrap();
            let bottom = sys.top_of(*members.last().unwrap()).unwrap() + 4.0;
            if !(span.y0 <= top - lt / 2.0 + 1e-3 && span.y0 > top - 2.0 && span.y1 >= bottom + lt / 2.0 - 1e-3 && span.y1 < bottom + 2.0) {
                fail(format!("{at}: group {gi} delimiter {:.2}..{:.2} over staves {top:.2}..{bottom:.2}", span.y0, span.y1));
            }
        }
        // Connecting bar lines: between neighbouring shown staves of one brace or bracket.
        let tops = &sys.staff_tops;
        for it in sys.items.iter().filter(|i| i.role == Role::BarLine && i.staff.is_none()) {
            let Shape::Line { y0, y1, .. } = it.shape else { continue };
            let pos = (0..tops.len().saturating_sub(1)).find(|&i| (tops[i] + 4.0 - y0).abs() < 1e-3 && (tops[i + 1] - y1).abs() < 1e-3);
            match pos {
                Some(i) if brace_or_bracket(piece, list[i], list[i + 1]) => {}
                _ => fail(format!("{at}: a connecting bar line {y0:.2}..{y1:.2} outside a brace or bracket")),
            }
        }
        let has_bars = sys.items.iter().any(|i| i.role == Role::BarLine && i.staff.is_some());
        for i in 0..list.len().saturating_sub(1) {
            if has_bars && brace_or_bracket(piece, list[i], list[i + 1]) {
                let joined = sys.items.iter().any(|it| {
                    it.role == Role::BarLine && it.staff.is_none() && matches!(it.shape, Shape::Line { y0, .. } if (y0 - tops[i] - 4.0).abs() < 1e-3)
                });
                if !joined {
                    fail(format!("{at}: staves {} and {} of one group are not joined", list[i], list[i + 1]));
                }
            }
        }
        // The system bar over two or more staves.
        let bar = sys.items.iter().any(|i| i.role == Role::SystemBar);
        if bar != (list.len() > 1) {
            fail(format!("{at}: system bar {bar} over {} staves", list.len()));
        }
        // Names of shown staves; a group's while a staff of it is shown.
        for it in sys.items.iter().filter(|i| i.role == Role::InstrumentName) {
            let ok = match it.addr.target {
                Target::Staff { staff, .. } => set.contains(&usize::from(staff)),
                Target::Group { group, .. } => {
                    let g = &piece.groups[usize::from(group)];
                    (g.first..=g.last).any(|s| set.contains(&s))
                }
                _ => false,
            };
            if !ok {
                fail(format!("{at}: name {} of nothing shown", eng.address(&it.addr)));
            }
        }
        let long = index == 0;
        for (gi, g) in piece.groups.iter().enumerate() {
            let text = if long { &g.name } else { &g.short_name };
            if text.as_deref().is_none_or(|t| t.trim().is_empty()) || !(g.first..=g.last).any(|s| set.contains(&s)) {
                continue;
            }
            let part = if long { NamePart::Name } else { NamePart::Short };
            if !sys.items.iter().any(|i| i.role == Role::InstrumentName && i.addr.target == Target::Group { group: gi as u16, part }) {
                fail(format!("{at}: group {gi} lost its name"));
            }
        }
    }
    // Measure boxes from the top shown staff's top line to the bottom one's bottom line.
    let engraved = Engraved { engraving: eng.clone(), warnings: Vec::new(), sources: SourceMap::default(), pickup: false, font: DEFAULT_FONT };
    let half = |s: usize| f32::from(piece.staves.get(s).map_or(5, |st| st.lines.max(1)) - 1) / 2.0;
    for (p, page) in eng.pages.iter().enumerate() {
        let boxes = engraved.measures(p);
        for sys in &page.systems {
            let list = shown(sys, piece);
            let (a, b) = (list[0], *list.last().unwrap());
            let top = sys.origin.1 + sys.staff_tops[0] + 2.0 - half(a) - 1.0;
            let bottom = sys.origin.1 + sys.staff_tops.last().unwrap() + 2.0 + half(b) + 1.0;
            for b in boxes.iter().filter(|b| (sys.first_measure..=sys.last_measure).contains(&b.k)) {
                let want = ((top / page.height).max(0.0), (bottom / page.height).min(1.0));
                if (b.rect.y0 - want.0).abs() > 1e-4 || (b.rect.y1 - want.1).abs() > 1e-4 {
                    fail(format!("page {p}: measure {} box {:.4}..{:.4}, staves {:.4}..{:.4}", b.k, b.rect.y0, b.rect.y1, want.0, want.1));
                }
            }
        }
    }
    // Nothing hidden: the same engraving.
    if systems(eng).iter().all(|s| s.staves.is_empty()) && dump(eng, f) != dump(off, f) {
        fail("nothing is hidden, yet the dump differs from hiding off".into());
    }
}

fn run(pieces: &[(String, Piece)]) -> (Vec<String>, usize, usize) {
    let f = font();
    let mut failures = Vec::new();
    let (mut hidden_systems, mut unchanged) = (0, 0);
    for (name, piece) in pieces {
        let notated = notation::notate(piece);
        for (label, opts) in modes() {
            let eng = layout::layout(piece, &notated, f, &opts);
            let off = layout::layout(piece, &notated, f, &Options { hide_empty: HideEmpty::Off, ..opts.clone() });
            invariants(&format!("{name} ({label})"), piece, &eng, &off, opts.hide_empty, &mut failures);
            let hiding = systems(&eng).iter().filter(|s| !s.staves.is_empty()).count();
            hidden_systems += hiding;
            unchanged += usize::from(hiding == 0);
        }
    }
    (failures, hidden_systems, unchanged)
}

#[test]
fn hiding_keeps_every_printed_thing_on_the_fixtures() {
    let (mut failures, hidden, unchanged) = run(&fixtures());
    println!("{hidden} systems hide staves, {unchanged} engravings hide none");
    failures.truncate(40);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(hidden > 20, "{hidden}");
    // Single staves never hide (an empty system shows all): most fixtures engrave as without.
    assert!(unchanged > 300, "{unchanged}");
}

#[test]
fn hiding_keeps_every_printed_thing_on_generated_scores() {
    let pieces = generated_pieces();
    let braces = pieces.iter().filter(|(_, p)| p.groups.iter().any(|g| g.kind == GroupKind::Brace)).count();
    let brackets = pieces.iter().filter(|(_, p)| p.groups.iter().any(|g| g.kind == GroupKind::Bracket)).count();
    assert!(braces >= 5 && brackets >= 5, "{braces} with braces, {brackets} with brackets");
    let (mut failures, hidden, _) = run(&pieces);
    println!("{hidden} systems hide staves");
    failures.truncate(40);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(hidden > 60, "{hidden}");
}

fn engrave(piece: &Piece, opts: &Options) -> Engraving {
    layout::layout(piece, &notation::notate(piece), font(), opts)
}

fn hide(mode: HideEmpty) -> Options {
    Options { hide_empty: mode, ..Options::default() }
}

/// The system holding the measure with bar label `label`.
fn system_of<'a>(eng: &'a Engraving, piece: &Piece, label: u32) -> &'a System {
    let k = piece.measures.iter().position(|m| m.label == label).unwrap();
    systems(eng).into_iter().find(|s| (s.first_measure..=s.last_measure).contains(&k)).unwrap()
}

#[test]
fn resting_staves_leave_their_systems() {
    // Flute, oboe (bars 1-3), clarinet (bars 13-18), bassoon.
    let piece = fixture("hide-basic");
    let eng = engrave(&piece, &hide(HideEmpty::All));
    let all = systems(&eng);
    assert!(all.len() >= 3, "{} systems", all.len());
    for sys in &all {
        let list = shown(sys, &piece);
        let labels = |k: usize| piece.measures[k].label;
        let (a, b) = (labels(sys.first_measure), labels(sys.last_measure));
        assert!(list.contains(&0) && list.contains(&3), "{a}-{b}: {list:?}");
        assert_eq!(list.contains(&1), a <= 3, "{a}-{b}: {list:?}");
        assert_eq!(list.contains(&2), b >= 13, "{a}-{b}: {list:?}");
    }
    let staves: usize = all.iter().map(|s| s.staff_tops.len()).sum();
    assert!(staves <= 4 * all.len() - 3, "{staves} staves in {} systems", all.len());
}

#[test]
fn a_mark_a_hairpin_a_slur_or_a_pedal_keeps_its_staff() {
    // Horn: `r2\mf` in bar 10, `R1\fermata` in bar 18. Trumpet: a hairpin from bar 5 to `\!` on a
    // rest at bar 11's first moment, so it is drawn to the bar line before bar 11. Clarinet: a
    // slur from bar 5 to bar 13. Piano (staves 4, 5): chords in bars 1-2, the pedal held to bar 9,
    // then rests.
    let piece = fixture("hide-spans");
    for opts in [hide(HideEmpty::All), Options { hide_empty: HideEmpty::All, ..Options::endless() }] {
        let eng = engrave(&piece, &opts);
        let on = |label: u32, staff: usize| shown(system_of(&eng, &piece, label), &piece).contains(&staff);
        assert!(on(10, 1) && on(18, 1), "horn");
        for label in 5..=10 {
            assert!(on(label, 2), "trumpet in bar {label}");
        }
        for label in 5..=13 {
            assert!(on(label, 3), "clarinet in bar {label}");
        }
        for label in 1..=9 {
            assert!(on(label, 4) && on(label, 5), "piano in bar {label}");
        }
        assert!(check(&eng, font()).is_empty(), "{:?}", check(&eng, font()));
    }
    // A system after all of it shows the flute and the horn's fermata only.
    let eng = engrave(&piece, &hide(HideEmpty::All));
    let last = *systems(&eng).last().unwrap();
    assert!(piece.measures[last.first_measure].label > 13, "the last system starts at bar {}", piece.measures[last.first_measure].label);
    assert_eq!(shown(last, &piece), [0, 1]);
}

/// A flute playing quarters throughout over an oboe and a cello, all in the treble clef, bar by
/// bar; `changes` are (stream, bar, text) put before that bar in the stream's assembly.
fn trio(ob: &[String], vc: &[String], changes: &[(&str, usize, &str)]) -> Piece {
    let n = ob.len();
    let mut src = String::from("\\version \"2.26.0\"\n\\language \"english\"\n\\header { tagline = ##f }\n");
    for k in 1..=n {
        src.push_str(&format!("fl.{k} = {{ c''4 e''4 g''4 e''4 }}\nob.{k} = {{ {} }}\nvc.{k} = {{ {} }}\n", ob[k - 1], vc[k - 1]));
    }
    for stream in ["fl", "ob", "vc"] {
        let refs: String = (1..=n)
            .map(|k| {
                let before: String = changes.iter().filter(|c| c.0 == stream && c.1 == k).map(|c| format!("{} ", c.2)).collect();
                format!("{before}\\{stream}.{k} | ")
            })
            .collect();
        src.push_str(&format!("{stream}Part = {{ \\clef treble \\key c \\major \\time 4/4 {refs}\\bar \"|.\" }}\n"));
    }
    src.push_str(
        "\\score { << \\new Staff \\with { instrumentName = \"Flute\" } \\flPart \\new Staff \\with { instrumentName = \"Oboe\" } \\obPart \
         \\new Staff \\with { instrumentName = \"Cello\" } \\vcPart >> \\layout {} \\midi {} }\n",
    );
    front::build(&src).unwrap_or_else(|e| panic!("{e}\n{src}")).0
}

/// `n` bars of whole-bar rests with the given bars (1-based) replaced.
fn bars(n: usize, music: &[(usize, &str)]) -> Vec<String> {
    (1..=n).map(|k| music.iter().find(|m| m.0 == k).map_or("R1", |m| m.1).to_string()).collect()
}

/// What the drawing stages print nothing for keeps no staff: a hairpin ended by `\!` at the first
/// moment of a system's first bar stops at the bar line before it; a slur never closed is not
/// drawn; a tuplet of spacers prints nothing.
#[test]
fn what_prints_nothing_keeps_no_staff() {
    let n = 32;
    let vc = bars(n, &[]);
    let opts = hide(HideEmpty::All);
    // The oboe's hairpin from bar `j` to `r1\!` in bar `j + 1`, for every `j + 1` that opens a system.
    let mut at_start = 0;
    for j in 4..24 {
        let ob = bars(n, &[(1, "e''1"), (2, "e''1"), (j, "e''1\\<"), (j + 1, "r1\\!")]);
        let piece = trio(&ob, &vc, &[]);
        let eng = engrave(&piece, &opts);
        for sys in systems(&eng).into_iter().filter(|s| piece.measures[s.first_measure].label as usize == j + 1) {
            assert!(!shown(sys, &piece).contains(&1), "the hairpin ended at bar {}: {:?}", j + 1, shown(sys, &piece));
            at_start += 1;
        }
        let mut failures = Vec::new();
        invariants(&format!("hairpin to bar {}", j + 1), &piece, &eng, &engrave(&piece, &hide(HideEmpty::Off)), HideEmpty::All, &mut failures);
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }
    assert!(at_start > 0, "no hairpin ends at a system's start");
    // A slur opened in bar 6 and never closed; a tuplet of spacers in bar 20.
    for (bar, music) in [(6, "e''1("), (20, "\\tuplet 3/2 { s4 s4 s4 } s2")] {
        let ob = bars(n, &[(1, "e''1"), (2, "e''1"), (bar, music)]);
        let piece = trio(&ob, &vc, &[]);
        let eng = engrave(&piece, &opts);
        let label = |k: usize| piece.measures[k].label as usize;
        let later: Vec<&System> = systems(&eng).into_iter().filter(|s| label(s.first_measure) > bar.max(2)).collect();
        assert!(!later.is_empty(), "{music}: no system after bar {bar}");
        for sys in later {
            assert!(!shown(sys, &piece).contains(&1), "{music}: bars {}-{}", label(sys.first_measure), label(sys.last_measure));
        }
        if bar > 2 {
            let sys = system_of(&eng, &piece, bar as u32);
            assert_eq!(shown(sys, &piece).contains(&1), label(sys.first_measure) <= 2, "{music}");
        }
    }
}

/// A hairpin of one `<< \\ >>` branch over resting bars keeps its staff shown to its own end,
/// whatever the other branch marks at its start, and every system it crosses draws a piece of it.
#[test]
fn a_branch_hairpin_keeps_its_staff_to_its_end() {
    let n = 32;
    let ob = bars(n, &[(1, "<< { c''1\\< } \\\\ { a'1\\p } >>"), (24, "c''1\\f")]);
    let piece = trio(&ob, &bars(n, &[]), &[]);
    for opts in [hide(HideEmpty::AfterFirst), hide(HideEmpty::All)] {
        let eng = engrave(&piece, &opts);
        let crossed: Vec<&System> = systems(&eng).into_iter().filter(|s| piece.measures[s.first_measure].label <= 23).collect();
        assert!(crossed.len() > 1, "{} systems", crossed.len());
        for sys in crossed {
            let bars = (piece.measures[sys.first_measure].label, piece.measures[sys.last_measure].label);
            assert!(shown(sys, &piece).contains(&1), "bars {bars:?}: {:?}", shown(sys, &piece));
            assert!(sys.items.iter().any(|it| it.role == Role::Hairpin && it.staff == Some(1)), "bars {bars:?}: no piece of the crescendo");
        }
    }
}

/// A hairpin nothing ends stops at its own bar line: the staff hides after its system.
#[test]
fn an_unended_hairpin_keeps_no_later_system() {
    let n = 32;
    let ob = bars(n, &[(1, "e''1"), (2, "e''1"), (6, "e''1\\<")]);
    let piece = trio(&ob, &bars(n, &[]), &[]);
    let eng = engrave(&piece, &hide(HideEmpty::All));
    let home = system_of(&eng, &piece, 6);
    assert!(shown(home, &piece).contains(&1));
    let later: Vec<&System> = systems(&eng).into_iter().filter(|s| s.first_measure > home.last_measure).collect();
    assert!(!later.is_empty());
    for sys in later {
        assert!(!shown(sys, &piece).contains(&1), "bars from {}: {:?}", piece.measures[sys.first_measure].label, shown(sys, &piece));
        assert!(!sys.items.iter().any(|it| it.role == Role::Hairpin), "a hairpin piece after its own bar");
    }
}

/// A clef or key change on a staff while it is hidden keeps it hidden; the first system that
/// shows it again draws the clef and key in effect at its line start.
#[test]
fn a_staff_returns_with_the_clef_and_key_it_changed_to_while_hidden() {
    let n = 32;
    let ob = bars(n, &(1..=n).map(|k| (k, "e''2 g''2")).collect::<Vec<_>>());
    // The cello plays bars 1-2 in the treble clef and C major, rests, changes to the bass clef in
    // bar 10 and to D major in bar 12 (the others change key too), and plays from bar 29.
    let vc = bars(n, &[(1, "c''4 d''4 e''4 f''4"), (2, "g''1"), (29, "d4 e4 fs4 g4"), (30, "a1"), (31, "d1"), (32, "d1")]);
    let changes = [("vc", 10, "\\clef bass"), ("vc", 12, "\\key d \\major"), ("fl", 12, "\\key d \\major"), ("ob", 12, "\\key d \\major")];
    let piece = trio(&ob, &vc, &changes);
    let f = font();
    for opts in [hide(HideEmpty::All), hide(HideEmpty::AfterFirst)] {
        let eng = engrave(&piece, &opts);
        let label = |k: usize| piece.measures[k].label as usize;
        let all = systems(&eng);
        // Hidden in every system of rests only, the systems of the changes among them.
        for sys in all.iter().filter(|s| label(s.first_measure) > 2 && label(s.last_measure) < 29) {
            assert!(!shown(sys, &piece).contains(&2), "bars {}-{}", label(sys.first_measure), label(sys.last_measure));
        }
        assert!(all.iter().any(|s| (label(s.first_measure)..=label(s.last_measure)).contains(&10) && label(s.first_measure) > 2));
        assert!(all.iter().any(|s| (label(s.first_measure)..=label(s.last_measure)).contains(&12) && label(s.first_measure) > 2));
        // Back from bar 29: a bass clef and two sharps at the line start, before the first note.
        let back = all.iter().find(|s| shown(s, &piece).contains(&2) && label(s.first_measure) > 2).expect("the cello returns");
        let on = |role: Role| -> Vec<(u32, f32)> {
            back.items
                .iter()
                .filter(|i| i.role == role && i.staff == Some(2))
                .filter_map(|i| match i.shape {
                    Shape::Glyph { code, x, .. } => Some((code, x)),
                    _ => None,
                })
                .collect()
        };
        let first_note = on(Role::NoteHead).iter().map(|h| h.1).fold(f32::INFINITY, f32::min);
        let clefs: Vec<u32> = on(Role::Clef).into_iter().filter(|c| c.1 < first_note).map(|c| c.0).collect();
        assert_eq!(clefs, [ariolos_engrave::smufl::F_CLEF], "{:?}", opts.hide_empty);
        let sharps = on(Role::KeySignature).into_iter().filter(|k| k.1 < first_note && k.0 == ariolos_engrave::smufl::ACCIDENTAL_SHARP).count();
        assert_eq!(sharps, 2, "{:?}", opts.hide_empty);
        assert!(check(&eng, f).is_empty(), "{:?}", check(&eng, f));
    }
}

#[test]
fn braces_go_together_and_brackets_follow_the_shown_staves() {
    // Woodwinds (flute, oboe to bar 4), timpani (bars 1-2, 17-18), piano (left hand to bar 6),
    // strings (violin I, violin II to bar 6, viola from bar 13, cello).
    let piece = fixture("hide-groups");
    let eng = engrave(&piece, &hide(HideEmpty::AfterFirst));
    let later: Vec<&System> = systems(&eng).into_iter().skip(1).collect();
    assert!(!later.is_empty());
    for sys in later {
        let list = shown(sys, &piece);
        // The piano's right hand plays throughout: both its staves.
        assert!(list.contains(&3) && list.contains(&4), "{list:?}");
        // The oboe and the second violins rest after the first system.
        assert!(!list.contains(&1) && !list.contains(&6), "{list:?}");
        // A lone flute keeps its group's name, without a bracket.
        let ww = sys.items.iter().filter(|i| matches!(i.addr.target, Target::Group { group: 0, .. })).map(|i| i.role).collect::<Vec<_>>();
        assert_eq!(ww, [Role::InstrumentName], "{ww:?}");
    }
    let mut failures = Vec::new();
    let off = engrave(&piece, &Options::default());
    invariants("hide-groups", &piece, &eng, &off, HideEmpty::AfterFirst, &mut failures);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_system_in_which_every_staff_rests_shows_them_all() {
    let piece = fixture("hide-all-rest");
    let eng = engrave(&piece, &hide(HideEmpty::All));
    let resting: Vec<&System> = systems(&eng).into_iter().filter(|s| printing(&piece, s.first_measure, s.last_measure).is_empty()).collect();
    assert!(!resting.is_empty(), "no system of rests only");
    for sys in resting {
        assert!(sys.staves.is_empty(), "{:?}", sys.staves);
        assert_eq!(sys.staff_tops.len(), 2);
    }
}

#[test]
fn what_stands_above_the_system_moves_to_the_top_shown_staff() {
    // The piccolo (staff 0) rests after bar 4; a tempo and a mark at bar 9, endings in bars
    // 15-16.
    let piece = fixture("hide-top-staff");
    for opts in [hide(HideEmpty::All), hide(HideEmpty::AfterFirst)] {
        let eng = engrave(&piece, &opts);
        let mut seen = BTreeSet::new();
        for sys in systems(&eng).into_iter().filter(|s| !s.staves.is_empty() && s.staves[0] != 0) {
            let top = sys.staves[0];
            assert_eq!(top, 1);
            for it in &sys.items {
                let bar_number = it.role == Role::Text && it.addr.derived && matches!(it.addr.target, Target::Measure { part: MeasurePart::Whole, .. });
                if !(matches!(it.role, Role::Tempo | Role::RehearsalMark | Role::Volta) || bar_number) {
                    continue;
                }
                seen.insert(if bar_number { "bar number".to_string() } else { format!("{:?}", it.role) });
                assert_eq!(it.staff, Some(top), "{:?}", it.role);
                // Above the top shown staff's top line.
                let b = item_bounds(&it.shape, font());
                assert!(b.y1 <= sys.staff_tops[0] + 0.05, "{:?} reaches {:.2}", it.role, b.y1);
            }
        }
        let want: BTreeSet<String> = ["Tempo", "RehearsalMark", "Volta", "bar number"].map(String::from).into();
        assert_eq!(seen, want);
        assert!(check(&eng, font()).is_empty(), "{:?}", check(&eng, font()));
    }
}

#[test]
fn after_first_keeps_the_first_system_and_the_strip_is_one_system() {
    // Oboe from bar 8, bassoon from bar 13, a triangle that never plays.
    let piece = fixture("hide-first");
    let after = engrave(&piece, &hide(HideEmpty::AfterFirst));
    assert!(systems(&after)[0].staves.is_empty());
    assert!(systems(&after).iter().skip(1).all(|s| !shown(s, &piece).contains(&3)));
    let all = engrave(&piece, &hide(HideEmpty::All));
    assert_eq!(shown(systems(&all)[0], &piece), [0]);
    // The strip is the first system: whole with after_first; with all, only the triangle goes.
    let strip = |mode| engrave(&piece, &Options { hide_empty: mode, ..Options::endless() });
    let s = strip(HideEmpty::AfterFirst);
    assert_eq!(systems(&s).len(), 1);
    assert!(systems(&s)[0].staves.is_empty());
    assert_eq!(systems(&strip(HideEmpty::All))[0].staves, [0, 1, 2]);
}

#[test]
fn the_reply_echoes_hiding_and_hides_in_the_pdf_too() {
    let src = std::fs::read_to_string(crate_dir().join("tests/fixtures/m7/hide-basic.ly")).unwrap();
    let req = |hide_empty| Request { display: Some(Display { hide_empty, ..Display::default() }), ..Request::default() };
    let reply: serde_json::Value = serde_json::from_str(&app::reply(&src, &req(HideEmpty::All)).unwrap()).unwrap();
    assert_eq!(reply["display"]["hide_empty"], "all");
    let plain: serde_json::Value = serde_json::from_str(&app::reply(&src, &req(HideEmpty::Off)).unwrap()).unwrap();
    assert!(plain["display"].get("hide_empty").is_none(), "{}", plain["display"]);
    assert_ne!(reply["pages"], plain["pages"]);
    let pdf = app::pdf(&src, &req(HideEmpty::All)).unwrap();
    assert!(pdf != app::pdf(&src, &req(HideEmpty::Off)).unwrap());
}

/// A page as wide as the default one and tall enough for every system: the paged view keeps the
/// cheapest breaks there (it looks for fewer lines only when they could save a page).
fn one_tall_page(mode: HideEmpty) -> Options {
    Options { view: View::Pages(PageSetup { height_mm: 100_000.0, ..PageSetup::default() }), hide_empty: mode, ..Options::default() }
}

#[test]
fn hiding_keeps_the_cheapest_breaks_and_may_change_those_that_save_a_page() {
    // README (hiding resting staves) and `layout/system.rs`: spacing and the names' room stay
    // the piece's, so the cheapest line breaks stay; the paged view may take one or two lines
    // fewer when that saves a page, and that choice sees the shorter systems, so the breaks it
    // takes may change.
    let mut pieces = fixtures();
    pieces.extend(generated_pieces());
    pieces.retain(|(_, p)| p.staves.len() > 1);
    let mut failures = Vec::new();
    let mut changed = 0;
    for (name, piece) in &pieces {
        let notated = notation::notate(piece);
        let lay = |opts: &Options| breaks(&layout::layout(piece, &notated, font(), opts));
        let cheapest = lay(&one_tall_page(HideEmpty::Off));
        let off = lay(&hide(HideEmpty::Off));
        for mode in [HideEmpty::AfterFirst, HideEmpty::All] {
            if lay(&one_tall_page(mode)) != cheapest {
                failures.push(format!("{name} ({mode:?}): the cheapest breaks change"));
            }
            let on = lay(&hide(mode));
            if on.len() > cheapest.len() || on.len() + layout::FEWER_LINES < cheapest.len() {
                failures.push(format!("{name} ({mode:?}): {} systems, {} cheapest lines", on.len(), cheapest.len()));
            }
            // With as many lines, the same breaks: fewer lines are the cheapest breaks of that count.
            if on.len() == off.len() && on != off {
                failures.push(format!("{name} ({mode:?}): other breaks with as many lines"));
            }
            changed += usize::from(on != off);
        }
    }
    failures.truncate(40);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    // Hiding does change the breaks taken somewhere (the claim this test pins down).
    assert!(changed > 0, "no engraving takes other breaks with hiding on");
    println!("{changed} engravings take other breaks with hiding on");
}
