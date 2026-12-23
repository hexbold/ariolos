//! Drum staves: `\new DrumStaff \with { … } \drumsPart`, bars in `\drummode`, drum
//! chords, rests, two voices in a bar; the drum table (staff positions, heads, stem sides,
//! technique signs) and the drawn heads. Fixtures: `tests/fixtures/m4/3.8-drums*.ly`.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ariolos_engrave::checks::check;
use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::Font;
use ariolos_engrave::front;
use ariolos_engrave::ir::{Clef, Drum, EventKind, Mark, Piece, Side, Sound, StaffKind};
use ariolos_engrave::layout::{self, Options};
use ariolos_engrave::notation::{self, drum_style, Dir, HeadStyle, Item, Limb, Notated};
use ariolos_engrave::scene::{Engraving, Role, Shape};
use ariolos_engrave::smufl::*;
use ariolos_engrave::Error;

fn font() -> &'static Font {
    ariolos_engrave::DEFAULT_FONT.font()
}

fn fixture(name: &str) -> String {
    std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m4").join(format!("{name}.ly")))
        .unwrap()
}

const HEAD: &str = "\\version \"2.26.0\"\n\\language \"english\"\n\\header { title = \"T\" tagline = ##f }\n";

/// One drum staff with bars `dr.1` .. and the assembly head `asm` before the references.
fn drums(bars: &[&str], asm: &str) -> String {
    let defs: String = bars.iter().enumerate().map(|(i, b)| format!("dr.{} = \\drummode {{ {b} }}\n", i + 1)).collect();
    let refs: String = (1..=bars.len()).map(|i| format!("\\dr.{i} | ")).collect();
    format!(
        "{HEAD}{defs}drumsPart = {{ {asm} {refs}\\bar \"|.\" }}\n\\score {{ \\new DrumStaff \\with {{ instrumentName = \"Drums\" shortInstrumentName = \"Dr.\" }} \\drumsPart \\layout {{}} \\midi {{}} }}\n"
    )
}

fn build(src: &str) -> (Piece, Vec<Error>) {
    front::build(src).unwrap_or_else(|e| panic!("refused: {e}"))
}

fn refused(src: &str) -> Error {
    match front::build(src) {
        Ok(_) => panic!("built, expected a refusal"),
        Err(e) => e,
    }
}

fn engrave(src: &str) -> (Piece, Notated, Engraving) {
    let (piece, _) = build(src);
    let notated = notation::notate(&piece);
    let eng = layout::layout(&piece, &notated, font(), &Options::default());
    let found = check(&eng, font());
    assert!(found.is_empty(), "{:?}", found);
    (piece, notated, eng)
}

/// General MIDI percussion keys with LilyPond's (long, short) names: the drum names strict
/// notation accepts.
const GM: &[(u8, &[(&str, &str)])] = &[
    (35, &[("acousticbassdrum", "bda")]),
    (36, &[("bassdrum", "bd")]),
    (37, &[("sidestick", "ss"), ("hisidestick", "ssh"), ("losidestick", "ssl")]),
    (38, &[("acousticsnare", "sna"), ("snare", "sn")]),
    (39, &[("handclap", "hc")]),
    (40, &[("electricsnare", "sne")]),
    (41, &[("lowfloortom", "tomfl")]),
    (42, &[("closedhihat", "hhc"), ("hihat", "hh")]),
    (43, &[("highfloortom", "tomfh")]),
    (44, &[("pedalhihat", "hhp"), ("splashhihat", "hhs")]),
    (45, &[("lowtom", "toml")]),
    (46, &[("openhihat", "hho"), ("halfopenhihat", "hhho")]),
    (47, &[("lowmidtom", "tomml")]),
    (48, &[("himidtom", "tommh")]),
    (49, &[("crashcymbala", "cymca"), ("crashcymbal", "cymc")]),
    (50, &[("hightom", "tomh")]),
    (51, &[("ridecymbala", "cymra"), ("ridecymbal", "cymr")]),
    (52, &[("chinesecymbal", "cymch")]),
    (53, &[("ridebell", "rb")]),
    (54, &[("tambourine", "tamb")]),
    (55, &[("splashcymbal", "cyms")]),
    (56, &[("cowbell", "cb")]),
    (57, &[("crashcymbalb", "cymcb")]),
    (58, &[("vibraslap", "vibs")]),
    (59, &[("ridecymbalb", "cymrb")]),
    (60, &[("hibongo", "boh"), ("openhibongo", "boho"), ("mutehibongo", "bohm")]),
    (61, &[("lobongo", "bol"), ("openlobongo", "bolo"), ("mutelobongo", "bolm")]),
    (62, &[("mutehiconga", "cghm"), ("muteloconga", "cglm")]),
    (63, &[("openhiconga", "cgho"), ("hiconga", "cgh")]),
    (64, &[("loconga", "cgl"), ("openloconga", "cglo")]),
    (65, &[("hitimbale", "timh")]),
    (66, &[("lotimbale", "timl")]),
    (67, &[("hiagogo", "agh")]),
    (68, &[("loagogo", "agl")]),
    (69, &[("cabasa", "cab")]),
    (70, &[("maracas", "mar")]),
    (71, &[("shortwhistle", "whs")]),
    (72, &[("longwhistle", "whl")]),
    (73, &[("shortguiro", "guis")]),
    (74, &[("longguiro", "guil"), ("guiro", "gui")]),
    (75, &[("claves", "cl")]),
    (76, &[("hiwoodblock", "wbh")]),
    (77, &[("lowoodblock", "wbl")]),
    (78, &[("mutecuica", "cuim")]),
    (79, &[("opencuica", "cuio")]),
    (80, &[("mutetriangle", "trim")]),
    (81, &[("opentriangle", "trio"), ("triangle", "tri")]),
];

fn drum(name: &str) -> Drum {
    Drum::from_name(name).unwrap_or_else(|| panic!("{name} is no drum"))
}

#[test]
fn every_strict_drum_name_is_a_drum() {
    let mut seen = BTreeSet::new();
    for (_, names) in GM {
        for &(long, short) in names.iter() {
            let d = drum(long);
            assert_eq!(Drum::from_name(short), Some(d), "{short}");
            assert_eq!((d.name(), d.short_name()), (long, short));
            seen.insert(d);
        }
    }
    assert_eq!(seen.len(), Drum::ALL.len(), "one drum per name");
    assert_eq!(Drum::from_name("c"), None);
    assert_eq!(Drum::from_name("tamtam"), None, "not a General MIDI name in gm.py");
}

/// The drum set as the common drumset key places it (see `notation::drum_style`).
#[test]
fn the_drum_set_sits_where_drummers_read_it() {
    let at = |n: &str| {
        let s = drum_style(drum(n));
        (s.pos, s.head, s.limb)
    };
    use HeadStyle::*;
    assert_eq!(at("bd"), (-3, Normal, Limb::Foot));
    assert_eq!(at("bda"), (-4, Normal, Limb::Foot));
    assert_eq!(at("sn"), (1, Normal, Limb::Hand));
    assert_eq!(at("ss"), (1, X, Limb::Hand), "cross stick: a cross in the snare's space");
    assert_eq!(at("hh"), (5, X, Limb::Hand));
    assert_eq!(at("hhp"), (-5, X, Limb::Foot));
    assert_eq!(at("cymr"), (4, X, Limb::Hand));
    assert_eq!(at("rb"), (4, Diamond, Limb::Hand));
    assert_eq!(at("cymc"), (6, X, Limb::Hand));
    assert_eq!(at("tomfh"), (-1, Normal, Limb::Hand), "the floor tom of a five-piece kit");
    assert_eq!(at("tommh"), (3, Normal, Limb::Hand));
    assert_eq!(at("tomml"), (2, Normal, Limb::Hand));
    // Six toms in pitch order, the snare's space left to the snare.
    let toms: Vec<i32> = ["tomfl", "tomfh", "toml", "tomml", "tommh", "tomh"].iter().map(|n| drum_style(drum(n)).pos).collect();
    assert!(toms.windows(2).all(|w| w[0] < w[1]) && !toms.contains(&1), "{toms:?}");
    // Hi-hat states and other techniques are signs, not other places.
    let script = |n: &str| drum_style(drum(n)).script;
    assert_eq!(script("hho"), Some(("open", Side::Above)));
    assert_eq!(script("hhho"), Some(("halfopen", Side::Above)));
    assert_eq!(script("hhs"), Some(("open", Side::Below)));
    assert_eq!(script("hh"), None);
    assert_eq!(script("hhc"), None, "a plain hi-hat note is closed");
    assert_eq!(script("cghm"), Some(("stopped", Side::Above)));
    assert_eq!(drum_style(drum("hho")).pos, drum_style(drum("hh")).pos);
}

/// Two names print the same only when they are one General MIDI sound, the acoustic and the
/// electric snare (a kit has one snare), or a hand drum on the place of a tom (a part rarely
/// has both); documented in `drum_style`.
#[test]
fn the_drum_table_keeps_instruments_apart() {
    let key_of = |d: Drum| GM.iter().find(|(_, ns)| ns.iter().any(|n| n.0 == d.name())).unwrap().0;
    let tom = |d: Drum| d.name().contains("tom");
    let hand_drum = |d: Drum| ["bongo", "conga", "timbale"].iter().any(|x| d.name().contains(x));
    for (i, &a) in Drum::ALL.iter().enumerate() {
        for &b in &Drum::ALL[i + 1..] {
            let (sa, sb) = (drum_style(a), drum_style(b));
            if (sa.pos, sa.head, sa.script) != (sb.pos, sb.head, sb.script) {
                continue;
            }
            let snares = a.name().contains("snare") && b.name().contains("snare");
            let ok = key_of(a) == key_of(b) || snares || (tom(a) && hand_drum(b)) || (hand_drum(a) && tom(b));
            assert!(ok, "{} and {} print the same", a.name(), b.name());
        }
    }
    // Every position lies within two ledger lines.
    assert!(Drum::ALL.iter().all(|&d| (-6..=9).contains(&drum_style(d).pos)));
}

#[test]
fn a_drum_staff_reads_as_drums() {
    let (piece, warnings) = build(&fixture("3.8-drums"));
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(piece.staves[1].kind, StaffKind::Drum);
    assert_eq!((piece.staves[1].name.as_deref(), piece.staves[1].short_name.as_deref()), (Some("Drums"), Some("Dr.")));
    assert_eq!(piece.measures[0].staves[1].clef, Clef::Percussion, "the default clef of a drum staff");
    assert_eq!(piece.measures[0].staves[0].clef, Clef::Bass);
    let drums_of = |m: usize| -> Vec<Vec<Drum>> {
        piece.measures[m].voices[1]
            .events
            .iter()
            .map(|e| match &e.kind {
                EventKind::Chord(h) => h.iter().map(|h| h.sound.drum().expect("a drum")).collect(),
                _ => Vec::new(),
            })
            .collect()
    };
    assert_eq!(drums_of(0), vec![vec![Drum::BassDrum], vec![Drum::Snare], vec![Drum::BassDrum], vec![Drum::Snare]]);
    assert_eq!(drums_of(1)[0], vec![Drum::BassDrum, Drum::HiHat]);
    assert_eq!(drums_of(2)[1], Vec::<Drum>::new(), "a rest");
    assert!(matches!(piece.measures[3].voices[1].events[0].kind, EventKind::MeasureRest));
    // The bass staff keeps its pitches.
    assert!(piece.measures[0].voices[0].events.iter().all(|e| matches!(&e.kind, EventKind::Chord(h) if h[0].pitch().is_some())));
}

#[test]
fn two_voices_in_a_drum_bar_are_read_from_the_source() {
    let src = fixture("3.8-drums-voices");
    let (piece, warnings) = build(&src);
    assert!(warnings.is_empty(), "{warnings:?}");
    let m = &piece.measures[1];
    let subs: Vec<u8> = m.voices[0].events.iter().map(|e| e.sub).collect();
    assert_eq!(subs, vec![1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2]);
    let hho = &m.voices[0].events[2];
    assert!(matches!(&hho.kind, EventKind::Chord(h) if h[0].sound == Sound::Drum(Drum::OpenHiHat)));
    assert_eq!(hho.marks, vec![Mark::Articulation { name: "open".into(), side: Side::Above }]);
    assert_eq!(hho.src.id(), "dr.2:2");
    // The model keeps these bars text-only; without the source they are refused.
    let parsed = ariolos_score::parse_detailed(&src).unwrap();
    let e = front::from_parsed(&parsed).expect_err("text-only bars need the source");
    assert_eq!((e.code, e.at.as_deref()), ("front.text_only", Some("dr.1")));
}

/// One voice: hands up, feet down, a group up when a hand plays in it; two voices as written.
#[test]
fn stems_follow_hands_and_feet_in_one_voice() {
    let (piece, notated, _) = engrave(&fixture("3.8-drums"));
    let stems = |m: usize| -> Vec<Option<Dir>> { notated.measures[m].voices[1].events.iter().map(|e| e.stem).collect() };
    assert_eq!(stems(0), vec![Some(Dir::Down), Some(Dir::Up), Some(Dir::Down), Some(Dir::Up)]);
    assert!(stems(1).iter().all(|s| *s == Some(Dir::Up)), "<bd hh>8 hh8 <sn hh>8 hh8 …");
    assert_eq!(stems(4)[0], Some(Dir::Up), "<bd cymc>2");
    assert_eq!(notated.measures[0].staves[1].key_signature, Vec::new());
    assert!(piece.measures[1].voices[1].events.iter().all(|e| !e.marks.iter().any(|m| matches!(m, Mark::Articulation { .. }))));

    let src = drums(&["<< { bd4 bd4 bd2 } \\\\ { hh4 hh4 hh2 } >>", "bd8 bd8 bd4 bd8 bd8 bd4"], "\\time 4/4");
    let (_, notated, _) = engrave(&src);
    let v = &notated.measures[0].voices[0];
    assert!(v.events[..3].iter().all(|e| e.stem == Some(Dir::Up)), "the first voice up, a bass drum too");
    assert!(v.events[3..].iter().all(|e| e.stem == Some(Dir::Down)), "the second voice down, a hi-hat too");
    let feet = &notated.measures[1].voices[0];
    assert!(feet.events.iter().all(|e| e.stem == Some(Dir::Down)));
    assert!(feet.beams.iter().all(|b| b.dir == Dir::Down));
}

#[test]
fn heads_are_drawn_in_their_drum_form() {
    let (piece, notated, eng) = engrave(&fixture("3.8-drums-kit"));
    // Notation: positions and forms from the table.
    let heads = |m: usize, e: usize| match &notated.measures[m].voices[0].events[e].item {
        Item::Chord(h) => h.iter().map(|h| (h.pos, h.style, h.accidental)).collect::<Vec<_>>(),
        other => panic!("{other:?}"),
    };
    assert_eq!(heads(4, 1), vec![(4, HeadStyle::Diamond, None)], "ride bell");
    assert_eq!(heads(6, 1), vec![(1, HeadStyle::Normal, None), (7, HeadStyle::CircleX, None)], "<sn cymch>2");
    assert!(piece.staves[0].kind == StaffKind::Drum);

    // Scene: the glyph of each head by element id.
    let mut glyphs: Vec<(String, u32)> = Vec::new();
    for sys in eng.pages.iter().flat_map(|p| &p.systems) {
        for it in sys.items.iter().filter(|i| i.role == Role::NoteHead) {
            if let (Shape::Glyph { code, .. }, Some(e)) = (&it.shape, it.element) {
                glyphs.push((eng.elements[e as usize].id.clone(), *code));
            }
        }
    }
    let of = |id: &str| -> BTreeSet<u32> { glyphs.iter().filter(|g| g.0 == id).map(|g| g.1).collect() };
    assert_eq!(of("dr.4:0"), BTreeSet::from([NOTEHEAD_X_BLACK]), "hi-hat");
    assert_eq!(of("dr.5:1"), BTreeSet::from([NOTEHEAD_DIAMOND_BLACK]), "ride bell");
    assert_eq!(of("dr.6:2"), BTreeSet::from([NOTEHEAD_CIRCLE_X]), "china");
    assert_eq!(of("dr.7:1"), BTreeSet::from([NOTEHEAD_HALF, NOTEHEAD_CIRCLE_X_HALF]), "<sn cymch>2");
    assert_eq!(of("dr.8:1"), BTreeSet::from([NOTEHEAD_HALF, NOTEHEAD_DIAMOND_HALF]), "<bd rb>2");
    assert_eq!(of("dr.9:0"), BTreeSet::from([NOTEHEAD_X_WHOLE]), "cymr1");
    assert!(eng.pages.iter().flat_map(|p| &p.systems).flat_map(|s| &s.items).all(|i| i.role != Role::Accidental));
    // Signs: o over the open hi-hat, o under the foot's splash.
    let arts = eng.pages.iter().flat_map(|p| &p.systems).flat_map(|s| &s.items).filter(|i| i.role == Role::Articulation).count();
    assert!(arts >= 4, "o, half-open, o under the foot, the accent: {arts}");

    let (_, _, eng) = engrave(&fixture("3.8-drums-percussion"));
    let codes: BTreeSet<u32> = eng
        .pages
        .iter()
        .flat_map(|p| &p.systems)
        .flat_map(|s| &s.items)
        .filter(|i| i.role == Role::NoteHead)
        .filter_map(|i| if let Shape::Glyph { code, .. } = i.shape { Some(code) } else { None })
        .collect();
    for code in [NOTEHEAD_TRIANGLE_UP_BLACK, NOTEHEAD_TRIANGLE_UP_HALF, NOTEHEAD_TRIANGLE_UP_WHOLE, NOTEHEAD_DIAMOND_BLACK, NOTEHEAD_CIRCLE_X, NOTEHEAD_CIRCLE_X_HALF] {
        assert!(codes.contains(&code), "U+{code:04X} not drawn");
    }
}

/// Heads of different forms in one chord meet the stem: a stem up runs along the right edge of
/// every head on its side, whatever its width.
#[test]
fn mixed_heads_share_one_stem() {
    let src = drums(&["<bd cymch>4 <sn tamb>4 <bd cb>4 <hhp rb>4", "<bd cymch>2 <bd cymc>2"], "\\time 4/4");
    let (_, _, eng) = engrave(&src);
    let sys = &eng.pages[0].systems[0];
    let ids: BTreeSet<u32> = sys.items.iter().filter(|i| i.role == Role::Stem).filter_map(|i| i.element).collect();
    assert_eq!(ids.len(), 6);
    for e in ids {
        let stem = sys.items.iter().find(|i| i.role == Role::Stem && i.element == Some(e)).unwrap();
        let Shape::Line { x0, .. } = stem.shape else { panic!("stem {stem:?}") };
        let width = match stem.shape {
            Shape::Line { width, .. } => width,
            _ => 0.0,
        };
        for head in sys.items.iter().filter(|i| i.role == Role::NoteHead && i.element == Some(e)) {
            let b = item_bounds(&head.shape, font());
            let right = x0 + width / 2.0;
            assert!((b.x1 - right).abs() < 0.12, "{}: head right {} stem right {right}", eng.elements[e as usize].id, b.x1);
        }
    }
}

#[test]
fn ties_join_equal_drums() {
    let src = drums(&["<bd cymc>2~ <bd cymc>2", "cymc2~ <cymc sn>2"], "\\time 4/4");
    let (_, notated, eng) = engrave(&src);
    let tied = |m: usize, e: usize| match &notated.measures[m].voices[0].events[e].item {
        Item::Chord(h) => h.iter().map(|h| h.tied).collect::<Vec<_>>(),
        other => panic!("{other:?}"),
    };
    assert_eq!(tied(0, 1), vec![true, true]);
    assert_eq!(tied(1, 1), vec![true, false], "only the crash continues");
    let ties = eng.pages.iter().flat_map(|p| &p.systems).flat_map(|s| &s.items).filter(|i| i.role == Role::Tie).count();
    assert_eq!(ties, 3);
}

#[test]
fn a_key_on_a_drum_staff_is_ignored() {
    let (piece, warnings) = build(&drums(&["bd4 sn4 bd4 sn4"], "\\clef percussion \\key d \\major \\time 4/4"));
    assert_eq!(warnings.iter().map(|w| w.code).collect::<Vec<_>>(), vec!["front.ignored"]);
    let notated = notation::notate(&piece);
    assert!(notated.measures[0].staves[0].key_signature.is_empty());
}

#[test]
fn drum_refusals() {
    let pitched_bars = |bars: &str| {
        format!("{HEAD}{bars}\ndrumsPart = {{ \\time 4/4 \\dr.1 | }}\n\\score {{ \\new DrumStaff \\drumsPart }}\n")
    };
    let cases: Vec<(String, &str, Option<&str>)> = vec![
        (drums(&["bd4 sn4 xyz4 sn4"], "\\time 4/4"), "front.drums", Some("dr.1")),
        (pitched_bars("dr.1 = { c'4 d'4 e'4 f'4 }"), "front.drums", Some("dr.1")),
        (
            format!("{HEAD}a.1 = \\drummode {{ bd4 sn4 bd4 sn4 }}\ntune = {{ \\clef treble \\time 4/4 \\a.1 | }}\n\\score {{ \\new Staff \\tune }}\n"),
            "front.drums",
            Some("a.1"),
        ),
        (drums(&["bd4 sn4 bd4 sn4"], "\\clef treble \\time 4/4"), "front.clef", Some("dr.1")),
        (
            format!("{HEAD}dr.1 = \\drummode {{ bd1 }}\ndrumsPart = {{ \\time 4/4 \\dr.1 | }}\n\\score {{ \\new DrumStaff << \\new DrumVoice \\drumsPart >> }}\n"),
            "front.drums",
            Some("\\new DrumStaff"),
        ),
        (
            format!("{HEAD}dr.1 = \\drummode {{ bd1 }}\ndrumsPart = {{ \\time 4/4 \\dr.1 | }}\n\\score {{ << \\new DrumVoice \\drumsPart >> }}\n"),
            "front.drums",
            Some("\\new DrumVoice"),
        ),
        // `{ }` nested in a drum bar stays text-only (only << \\ >> is read from the source).
        (drums(&["{ bd4 sn4 } bd4 sn4"], "\\time 4/4"), "front.text_only", Some("dr.1")),
    ];
    for (src, code, at) in cases {
        let e = refused(&src);
        assert_eq!((e.code, e.at.as_deref()), (code, at), "{e}\n{src}");
    }
}
