//! Notation decisions on hand-built IR. Bars are written in a tiny subset of strict notation
//! (`c''8 r8 <c' e'>4~ \tuplet 3/2 { … } \grace { … } << { … } \\ { … } >>`), parsed here so
//! the tests do not depend on the front end.

use ariolos_engrave::ir::*;
use ariolos_engrave::notation::*;
use ariolos_score::frac::Frac;

// ------------------------------------------------------------------------------------------
// Builders
// ------------------------------------------------------------------------------------------

fn q(n: i128, d: i128) -> Frac {
    Frac::new(n, d).unwrap()
}

struct P<'a> {
    s: &'a [u8],
    i: usize,
    events: Vec<Event>,
    tuplets: Vec<TupletSpan>,
    grace_groups: Vec<GraceGroup>,
    stream: String,
    label: u32,
}

impl P<'_> {
    fn ws(&mut self) {
        while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }
    fn eat(&mut self, t: &str) -> bool {
        self.ws();
        if self.s[self.i..].starts_with(t.as_bytes()) {
            self.i += t.len();
            true
        } else {
            false
        }
    }
    fn expect(&mut self, t: &str) {
        assert!(self.eat(t), "expected {t} at {} in {:?}", self.i, std::str::from_utf8(self.s));
    }
    fn peek(&self) -> u8 {
        self.s.get(self.i).copied().unwrap_or(0)
    }
    fn number(&mut self) -> u32 {
        let start = self.i;
        while self.peek().is_ascii_digit() {
            self.i += 1;
        }
        std::str::from_utf8(&self.s[start..self.i]).unwrap().parse().unwrap()
    }
    fn written(&mut self) -> Written {
        let base = if self.eat("\\breve") { -1 } else { self.number().trailing_zeros() as i8 };
        let mut dots = 0;
        while self.peek() == b'.' {
            self.i += 1;
            dots += 1;
        }
        Written { base, dots }
    }
    fn pitch(&mut self) -> Head {
        let step = match self.peek() {
            b'c' => 0,
            b'd' => 1,
            b'e' => 2,
            b'f' => 3,
            b'g' => 4,
            b'a' => 5,
            b'b' => 6,
            c => panic!("pitch {}", c as char),
        };
        self.i += 1;
        let mut alter = 0;
        for (suffix, a) in [("ss", 2), ("s", 1), ("ff", -2), ("f", -1)] {
            if self.s[self.i..].starts_with(suffix.as_bytes()) {
                alter = a;
                self.i += suffix.len();
                break;
            }
        }
        let mut octave = 3;
        loop {
            match self.peek() {
                b'\'' => octave += 1,
                b',' => octave -= 1,
                _ => break,
            }
            self.i += 1;
        }
        let accidental = match self.peek() {
            b'!' => {
                self.i += 1;
                AccidentalRequest::Forced
            }
            b'?' => {
                self.i += 1;
                AccidentalRequest::Cautionary
            }
            _ => AccidentalRequest::Auto,
        };
        Head { sound: Sound::Pitch(Pitch { octave, step, alter }), accidental, tie: false, tie_side: Side::Auto }
    }
    fn push(
        &mut self,
        t: Frac,
        w: Written,
        kind: EventKind,
        sub: u8,
        scale: Frac,
        grace: Option<GraceKind>,
    ) -> Frac {
        let mut d = Frac::new(1, 1i128 << (w.base + 1)).unwrap().checked_mul(Frac::int(2)).unwrap();
        let mut add = d;
        for _ in 0..w.dots {
            add = add.checked_mul(q(1, 2)).unwrap();
            d = d.checked_add(add).unwrap();
        }
        let dur = if grace.is_some() { Frac::ZERO } else { d.checked_mul(scale).unwrap() };
        let index = self.events.len() as u32;
        self.events.push(Event {
            onset: t,
            grace_before: if grace.is_some() { d.checked_mul(scale).unwrap() } else { Frac::ZERO },
            dur,
            written: w,
            kind,
            rest_at: None,
            staff: None,
            sub,
            grace,
            marks: Vec::new(),
            beam: None,
            beam_holds: false,
            part_label: None,
            src: SrcRef { stream: self.stream.clone(), label: self.label, index },
        });
        t.checked_add(dur).unwrap()
    }
    fn seq(&mut self, mut t: Frac, sub: u8, scale: Frac, grace: Option<GraceKind>) -> Frac {
        loop {
            self.ws();
            if self.i >= self.s.len() || self.peek() == b'}' {
                return t;
            }
            if self.eat("<<") {
                let mut end = t;
                let mut branch = 1;
                loop {
                    self.expect("{");
                    end = end.max(self.seq(t, branch, scale, grace));
                    self.expect("}");
                    if !self.eat("\\\\") {
                        break;
                    }
                    branch += 1;
                }
                self.expect(">>");
                t = end;
            } else if self.eat("\\tuplet") {
                self.ws();
                let actual = self.number();
                self.expect("/");
                let normal = self.number();
                self.expect("{");
                let first = self.events.len();
                let inner = scale.checked_mul(q(normal.into(), actual.into())).unwrap();
                t = self.seq(t, sub, inner, grace);
                self.expect("}");
                self.tuplets.push(TupletSpan {
                    first,
                    last: self.events.len() - 1,
                    actual,
                    normal,
                });
            } else if self.eat("\\grace")
                || self.eat("\\acciaccatura")
                || self.eat("\\appoggiatura")
            {
                self.expect("{");
                let first = self.events.len();
                self.seq(t, sub, scale, Some(GraceKind::Grace));
                self.expect("}");
                if self.events.len() > first {
                    self.grace_groups.push(GraceGroup { first, last: self.events.len() - 1 });
                }
            } else {
                t = self.event(t, sub, scale, grace);
            }
        }
    }
    fn event(&mut self, t: Frac, sub: u8, scale: Frac, grace: Option<GraceKind>) -> Frac {
        let c = self.peek();
        let kind = match c {
            b'<' => {
                self.i += 1;
                let mut heads = Vec::new();
                loop {
                    self.ws();
                    if self.peek() == b'>' {
                        self.i += 1;
                        break;
                    }
                    let mut h = self.pitch();
                    if self.peek() == b'~' {
                        self.i += 1;
                        h.tie = true;
                    }
                    heads.push(h);
                }
                EventKind::Chord(heads)
            }
            b'r' => {
                self.i += 1;
                EventKind::Rest
            }
            b'R' => {
                self.i += 1;
                EventKind::MeasureRest
            }
            b's' => {
                self.i += 1;
                EventKind::Spacer
            }
            _ => EventKind::Chord(vec![self.pitch()]),
        };
        let w = self.written();
        let mut kind = kind;
        if self.peek() == b'~' {
            self.i += 1;
            if let EventKind::Chord(heads) = &mut kind {
                for h in heads {
                    h.tie = true;
                }
            }
        }
        self.push(t, w, kind, sub, scale, grace)
    }
}

/// Events, tuplets, grace blocks and length of one bar.
fn bar(text: &str, stream: &str, label: u32) -> (Vec<Event>, Vec<TupletSpan>, Vec<GraceGroup>, Frac) {
    let mut p = P {
        s: text.as_bytes(),
        i: 0,
        events: Vec::new(),
        tuplets: Vec::new(),
        grace_groups: Vec::new(),
        stream: stream.into(),
        label,
    };
    let len = p.seq(Frac::ZERO, 0, Frac::int(1), None);
    p.ws();
    let mut phases = std::collections::BTreeMap::new();
    for e in p.events.iter_mut().rev().filter(|e| e.grace.is_some()) {
        let phase = phases.entry((e.onset, e.sub)).or_insert(Frac::ZERO);
        *phase = phase.checked_add(e.grace_before).unwrap();
        e.grace_before = *phase;
    }
    assert_eq!(p.i, text.len(), "unparsed rest in {text:?}");
    (p.events, p.tuplets, p.grace_groups, len)
}

fn time(s: &str) -> TimeSig {
    // "3/4" or "2,2,3 7/8"
    let (groups, frac) = match s.split_once(' ') {
        Some((g, f)) => (Some(g), f),
        None => (None, s),
    };
    let (n, d) = frac.split_once('/').unwrap();
    let groups = match groups {
        Some(g) => g.split(',').map(|x| x.parse().unwrap()).collect(),
        None => vec![n.parse().unwrap()],
    };
    TimeSig { groups, den: d.parse().unwrap() }
}

struct Spec<'a> {
    time: &'a str,
    /// Clef and key per staff.
    staves: Vec<(Clef, i8)>,
    /// Staff and role per voice.
    voices: Vec<(usize, Option<u8>)>,
    /// Per measure, per voice: the bar text.
    bars: Vec<Vec<&'a str>>,
    /// The first measure is a pickup of its parsed length.
    pickup: bool,
}

fn build(spec: Spec) -> Piece {
    let ts = time(spec.time);
    let meter = q(ts.num().into(), ts.den.into());
    let voices: Vec<Voice> = spec
        .voices
        .iter()
        .enumerate()
        .map(|(k, &(staff, role))| Voice { stream: format!("v{k}"), staff, role, pedal: false })
        .collect();
    let measures = spec
        .bars
        .iter()
        .enumerate()
        .map(|(mi, texts)| {
            let label = if spec.pickup { mi as u32 } else { mi as u32 + 1 };
            let mut length = meter;
            let vms = texts
                .iter()
                .enumerate()
                .map(|(v, text)| {
                    let (events, tuplets, grace_groups, len) = bar(text, &voices[v].stream, label);
                    if spec.pickup && mi == 0 {
                        length = len;
                    }
                    VoiceMeasure { voice: v, events, tuplets, grace_groups }
                })
                .collect();
            Measure {
                label,
                length,
                time: ts.clone(),
                time_change: mi == 0,
                staves: spec
                    .staves
                    .iter()
                    .map(|&(clef, fifths)| StaffAttrs {
                        clef,
                        clef_change: mi == 0,
                        key: KeySig { fifths },
                        key_change: mi == 0,
                        ottava: 0,
                        ottava_change: false,
                    })
                    .collect(),
                bar_end: BarLine::Single,
                tempo: None,
                mark: None,
                bar_marks: vec![],
                clef_changes: vec![],
                ottava_changes: vec![],
                tempo_changes: vec![],
                voices: vms,
            }
        })
        .collect();
    Piece {
        header: Header::default(),
        staves: spec
            .staves
            .iter()
            .map(|_| Staff { name: None, short_name: None, kind: StaffKind::Pitched, lines: 5, merged_into: None })
            .collect(),
        groups: Vec::new(),
        voices,
        measures,
        lyrics: Vec::new(),
        repeats: Vec::new(),
    }
}

/// One voice on one staff.
fn single(time_sig: &str, clef: Clef, key: i8, bars: &[&str]) -> Piece {
    build(Spec {
        time: time_sig,
        staves: vec![(clef, key)],
        voices: vec![(0, None)],
        bars: bars.iter().map(|b| vec![*b]).collect(),
        pickup: false,
    })
}

fn voice0(n: &Notated, measure: usize) -> &VoiceNotation {
    &n.measures[measure].voices[0]
}

/// Beam groups of measure `m`, voice 0, as event index lists.
fn groups(n: &Notated, m: usize) -> Vec<Vec<usize>> {
    voice0(n, m).beams.iter().map(|g| g.events.clone()).collect()
}

fn beams_of(time_sig: &str, text: &str) -> Vec<Vec<usize>> {
    groups(&notate(&single(time_sig, Clef::Treble, 0, &[text])), 0)
}

fn heads(e: &EventNotation) -> &[HeadNotation] {
    match &e.item {
        Item::Chord(h) => h,
        other => panic!("not a chord: {other:?}"),
    }
}

/// Printed signs of every head of measure `m`, voice `v`, in event order, as short strings.
fn signs(n: &Notated, m: usize, v: usize) -> Vec<String> {
    let mut out = Vec::new();
    for e in &n.measures[m].voices[v].events {
        if let Item::Chord(hs) = &e.item {
            for h in hs {
                out.push(match h.accidental {
                    None => "-".to_string(),
                    Some(a) => {
                        let s = match a.sign {
                            Sign::DoubleFlat => "bb",
                            Sign::Flat => "b",
                            Sign::Natural => "n",
                            Sign::Sharp => "#",
                            Sign::DoubleSharp => "x",
                            Sign::NaturalFlat => "nb",
                            Sign::NaturalSharp => "n#",
                        };
                        if a.cautionary {
                            format!("({s})")
                        } else {
                            s.to_string()
                        }
                    }
                });
            }
        }
    }
    out
}

fn stems(n: &Notated, m: usize, v: usize) -> String {
    n.measures[m].voices[v]
        .events
        .iter()
        .map(|e| match e.stem {
            Some(Dir::Up) => 'u',
            Some(Dir::Down) => 'd',
            None => '.',
        })
        .collect()
}

// ------------------------------------------------------------------------------------------
// Staff positions, heads, dots, flags
// ------------------------------------------------------------------------------------------

#[test]
fn staff_positions_follow_the_clef() {
    let p = |octave, step| Pitch { octave, step, alter: 0 };
    assert_eq!(staff_pos(Clef::Treble, p(4, 6)), 0); // b'
    assert_eq!(staff_pos(Clef::Treble, p(4, 0)), -6); // c'
    assert_eq!(staff_pos(Clef::Treble, p(5, 3)), 4); // f'' top line
    assert_eq!(staff_pos(Clef::Bass, p(3, 1)), 0); // d
    assert_eq!(staff_pos(Clef::Bass, p(2, 4)), -4); // g, bottom line
    assert_eq!(staff_pos(Clef::Alto, p(4, 0)), 0); // c'
    assert_eq!(staff_pos(Clef::Tenor, p(3, 5)), 0); // a
                                                    // Octave clefs show the note an octave above its sounding pitch.
    assert_eq!(staff_pos(Clef::Treble8, p(3, 6)), 0); // b sounds, b' is written
    assert_eq!(staff_pos(Clef::Bass8, p(2, 1)), 0); // d, sounds, d is written
    // A percussion clef on a pitched staff: middle C on the middle line, as LilyPond 2.26 sets
    // them (measured: c' 0, d' 1, b -1, g -3, c'' 7, f'' 10, c -7, c''' 14).
    for (octave, step, pos) in [(4, 0, 0), (4, 1, 1), (3, 6, -1), (3, 4, -3), (5, 0, 7), (5, 3, 10), (3, 0, -7), (6, 0, 14)] {
        assert_eq!(staff_pos(Clef::Percussion, p(octave, step)), pos, "{octave} {step}");
    }

    let n = notate(&single("4/4", Clef::Bass, 0, &["<c e g>2 c'2"]));
    let v = voice0(&n, 0);
    assert_eq!(heads(&v.events[0]).iter().map(|h| h.pos).collect::<Vec<_>>(), vec![-1, 1, 3]);
    assert_eq!(heads(&v.events[1])[0].pos, 6);
}

#[test]
fn head_shapes_dots_and_flags_follow_the_written_duration() {
    let n = notate(&single(
        "4/2",
        Clef::Treble,
        0,
        &["c''\\breve c''1 c''2. c''4.. c''8 c''16 c''32 c''64 c''128"],
    ));
    let v = voice0(&n, 0);
    let shapes: Vec<HeadShape> = v.events.iter().map(|e| heads(e)[0].shape).collect();
    use HeadShape::*;
    assert_eq!(shapes, vec![DoubleWhole, Whole, Half, Black, Black, Black, Black, Black, Black]);
    assert_eq!(
        v.events.iter().map(|e| e.dots).collect::<Vec<_>>(),
        vec![0, 0, 1, 2, 0, 0, 0, 0, 0]
    );
    assert_eq!(
        v.events.iter().map(|e| e.flags).collect::<Vec<_>>(),
        vec![0, 0, 0, 0, 1, 2, 3, 4, 5]
    );
    // Breve and whole note have no stem.
    assert_eq!(&stems(&n, 0, 0)[..3], "..d");
}

// ------------------------------------------------------------------------------------------
// Accidentals
// ------------------------------------------------------------------------------------------

#[test]
fn accidentals_follow_key_and_last_to_the_bar_line() {
    // G major: f' sharp is in the key; f' natural needs a sign, and again the sharp after it.
    let n = notate(&single("4/4", Clef::Treble, 1, &["fs'4 f'4 f'4 fs'4", "f'4 fs'4 c'4 cs'4"]));
    assert_eq!(signs(&n, 0, 0), ["-", "n", "-", "#"]);
    // A new measure starts from the key again.
    assert_eq!(signs(&n, 1, 0), ["n", "#", "-", "#"]);
}

#[test]
fn accidentals_are_remembered_per_octave_only() {
    let n = notate(&single("4/4", Clef::Treble, 0, &["cs'4 cs''4 c''4 cs'4"]));
    assert_eq!(signs(&n, 0, 0), ["#", "#", "n", "-"]);
}

#[test]
fn forced_cautionary_and_restored_signs() {
    // As LilyPond prints it: c''? gets a parenthesised natural, c''! a plain one.
    let n = notate(&single(
        "4/4",
        Clef::Treble,
        0,
        &["cs''4 c''?4 c''!4 cs''4", "fss'4 fs'4 f'4 bff'4", "bff'4 bf'4 r2"],
    ));
    assert_eq!(signs(&n, 0, 0), ["#", "(n)", "n", "#"]);
    // extraNatural: double sharp to sharp prints natural-sharp.
    assert_eq!(signs(&n, 1, 0), ["x", "n#", "n", "bb"]);
    assert_eq!(signs(&n, 2, 0), ["bb", "nb"]);
    // A forced sign on a note the key already alters.
    let n = notate(&single("4/4", Clef::Treble, 2, &["fs'!4 fs'4 cs''?4 r4"]));
    assert_eq!(signs(&n, 0, 0), ["#", "-", "(#)"]);
}

#[test]
fn chord_heads_are_judged_together() {
    // A split unison prints both signs and leaves its line unknown, so the next c' prints its
    // natural again. LilyPond prints only the sharp, and nothing on the second c'.
    let n = notate(&single("4/4", Clef::Treble, 0, &["<c' cs'>2 c'2"]));
    assert_eq!(signs(&n, 0, 0), ["n", "#", "n"]);
}

#[test]
fn tied_notes_print_no_sign_and_leave_the_line_unknown() {
    // Tie over the bar line: no sign on the continuation, then the sign again (LilyPond).
    let n = notate(&single("4/4", Clef::Treble, 0, &["r2 fs'2~", "fs'4 fs'4 f'4 fs'4"]));
    assert_eq!(signs(&n, 0, 0), ["#"]);
    assert_eq!(signs(&n, 1, 0), ["-", "#", "n", "#"]);
    assert!(heads(&voice0(&n, 1).events[0])[0].tied);
    assert!(!heads(&voice0(&n, 1).events[1])[0].tied);
    // A tie inside the bar: the continuation inherits the sign.
    let n = notate(&single("4/4", Clef::Treble, 0, &["fs'2~ fs'4 fs'4"]));
    assert_eq!(signs(&n, 0, 0), ["#", "-", "-"]);
    // A tied chord with a per-note tie: only the tied head continues.
    let n = notate(&single("4/4", Clef::Treble, 0, &["<cs'~ es'>2 <cs' es'>2"]));
    assert_eq!(signs(&n, 0, 0), ["#", "#", "-", "-"]);
    let hs = heads(&voice0(&n, 0).events[1]);
    assert!(hs[0].tied && !hs[1].tied);
    // The tie carries in the state.
    let (_, state) = notate_measure(
        &single("4/4", Clef::Treble, 0, &["r2 <c' fs'>2~"]),
        0,
        &CarryState::default(),
    );
    assert_eq!(state.ties.len(), 2);
}

#[test]
fn voices_on_one_staff_share_the_memory() {
    let piece = build(Spec {
        time: "4/4",
        staves: vec![(Clef::Treble, 0)],
        voices: vec![(0, Some(1)), (0, Some(2))],
        bars: vec![vec!["fs'2 f'2", "f'4 f'4 f'4 f'4"]],
        pickup: false,
    });
    let n = notate(&piece);
    // Together at 0, f sharp and f natural: both print their sign and the line is unknown.
    // So voice 2's f' at 1/4 prints its natural again; voice 1's f' at 1/2 shares the moment
    // with voice 2's and is judged against the natural set at 1/4.
    assert_eq!(signs(&n, 0, 0), ["#", "-"]);
    assert_eq!(signs(&n, 0, 1), ["n", "n", "-", "-"]);
}

/// Printed signs of measure `m`, voice `v`, per `<< \\ >>` branch (0 outside one, then 1,
/// 2, ...), each in event order.
fn signs_by_branch(piece: &Piece, n: &Notated, m: usize, v: usize) -> Vec<Vec<String>> {
    let mut out: Vec<(u8, Vec<String>)> = Vec::new();
    for (e, en) in piece.measures[m].voices[v].events.iter().zip(&n.measures[m].voices[v].events) {
        let Item::Chord(hs) = &en.item else { continue };
        let k = match out.iter().position(|(b, _)| *b == e.sub) {
            Some(k) => k,
            None => {
                out.push((e.sub, Vec::new()));
                out.len() - 1
            }
        };
        out[k].1.extend(hs.iter().map(|h| sign_text(h.accidental).unwrap_or_else(|| "-".into())));
    }
    out.sort_by_key(|(b, _)| *b);
    out.into_iter().map(|(_, v)| v).collect()
}

fn two_voices(key: i8, v1: &str, v2: &str) -> Piece {
    build(Spec {
        time: "4/4",
        staves: vec![(Clef::Treble, key)],
        voices: vec![(0, Some(1)), (0, Some(2))],
        bars: vec![vec![v1, v2]],
        pickup: false,
    })
}

#[test]
fn heads_struck_together_with_other_alterations_print_every_sign() {
    // f'' and f-sharp'' in two branches, at one moment and in turn: every head struck with
    // another alteration on its line prints its sign, and the line is unknown after it.
    let bars = [
        "<< { fs''4 f''4 g''2 } \\\\ { fs''4 fs''4 g''2 } >>",
        "<< { fs''4 fs''4 g''2 } \\\\ { fs''4 f''4 g''2 } >>",
        "<< { f''2 fs''4 g''4 } \\\\ { r4 fs''4 f''4 g''4 } >>",
        "<< { fs''2 g''4 f''4 } \\\\ { f''4 f''4 g''4 fs''4 } >>",
    ];
    let piece = single("4/4", Clef::Treble, 0, &bars);
    let n = notate(&piece);
    let expected: [[&[&str]; 2]; 4] = [
        [&["#", "n", "-"], &["#", "#", "-"]],
        [&["#", "#", "-"], &["#", "n", "-"]],
        [&["-", "#", "-"], &["#", "n", "-"]],
        [&["#", "-", "n"], &["n", "n", "-", "#"]],
    ];
    for (m, want) in expected.iter().enumerate() {
        assert_eq!(signs_by_branch(&piece, &n, m, 0), want.map(|b| b.to_vec()), "bar {}", m + 1);
    }
    // Two voices of their own.
    let n = notate(&two_voices(0, "fs''4 f''4 g''2", "f''4 fs''4 g''2"));
    assert_eq!(signs(&n, 0, 0), ["#", "n", "-"]);
    assert_eq!(signs(&n, 0, 1), ["n", "#", "-"]);
    // One chord, twice, then the line is unknown.
    let n = notate(&single("4/4", Clef::Treble, 0, &["fs''4 <f'' fs''>4 <f'' fs''>4 f''4"]));
    assert_eq!(signs(&n, 0, 0), ["#", "n", "#", "n", "#", "n"]);
    // A grace chord is a moment of its own.
    let n = notate(&single("4/4", Clef::Treble, 0, &["\\grace { <f'' fs''>16 } g''4 f''4 fs''4 r4"]));
    assert_eq!(signs(&n, 0, 0), ["n", "#", "-", "n", "#"]);
    // A head tied into the moment beside a struck head of another alteration: voice 1's held f
    // and voice 2's f-sharp at 1/2 both print their sign, and the line is unknown after it.
    let n = notate(&two_voices(0, "f''2~ f''2", "r4 fs''4 fs''4 fs''4"));
    assert_eq!(signs(&n, 0, 0), ["-", "n"]);
    assert_eq!(signs(&n, 0, 1), ["#", "#", "#"]);
    // Two heads tied into the moment are no clash: nothing is struck, nothing is printed.
    let n = notate(&two_voices(0, "f''2~ f''2", "fs''2~ fs''2"));
    assert_eq!(signs(&n, 0, 0), ["n", "-"]);
    assert_eq!(signs(&n, 0, 1), ["#", "-"]);
    // A tied head beside a struck head of its own alteration prints none.
    let n = notate(&two_voices(0, "fs''2~ fs''2", "r4 fs''4 fs''4 fs''4"));
    assert_eq!(signs(&n, 0, 0), ["#", "-"]);
    assert_eq!(signs(&n, 0, 1), ["-", "-", "-"]);
    // A unison of equal pitches is no clash: one sign each (drawn once when shared).
    let n = notate(&two_voices(0, "fs''2 g''2", "fs''2 e''2"));
    assert_eq!(signs(&n, 0, 0), ["#", "-"]);
    assert_eq!(signs(&n, 0, 1), ["#", "-"]);
}

#[test]
fn grace_notes_of_one_column_are_judged_together() {
    // E-flat major: the two voices' grace notes before beat 1 stand in one
    // column, d'' beside d-flat'': both print their sign, as heads struck together do; so do
    // b-flat' and b-sharp' before beat 3.
    let bars = [
        "<< { \\grace { d''16 } ef''4 r2. } \\\\ { \\grace { df''16 } c''4 r2. } >>",
        "<< { r2 \\grace { bf'16 } gf'4 r4 } \\\\ { r2 \\grace { bs'16 } gf'4 r4 } >>",
    ];
    let piece = single("4/4", Clef::Treble, -3, &bars);
    let n = notate(&piece);
    assert_eq!(signs_by_branch(&piece, &n, 0, 0), [vec!["n", "-"], vec!["b", "-"]]);
    assert_eq!(signs_by_branch(&piece, &n, 1, 0), [vec!["b", "b"], vec!["#", "b"]]);
    // Columns count back from the main note: voice 1's first grace note stands alone, its
    // second beside voice 2's only one.
    let piece = single("4/4", Clef::Treble, 0, &["<< { \\grace { f''16 fs''16 } g''4 r2. } \\\\ { \\grace { f''16 } e''4 r2. } >>"]);
    let n = notate(&piece);
    assert_eq!(signs_by_branch(&piece, &n, 0, 0), [vec!["-", "#", "-"], vec!["n", "-"]]);
}

/// Deterministic xorshift for the generated cases.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

fn alter_of(a: PrintedAccidental) -> i8 {
    match a.sign {
        Sign::DoubleFlat => -2,
        Sign::Flat | Sign::NaturalFlat => -1,
        Sign::Natural => 0,
        Sign::Sharp | Sign::NaturalSharp => 1,
        Sign::DoubleSharp => 2,
    }
}

/// A head as the reader sees it: onset, line and octave, alteration, the alteration its sign
/// shows, tied in, voice.
type ReadHead = (Frac, (i8, u8), i8, Option<i8>, bool, usize);

/// Two bars for each of two or three voices of one staff, on a few lines (f', g', f'') with
/// random alterations, chords (split unisons among them), rests and ties.
fn reader_case(rng: &mut Rng) -> (i8, Vec<[String; 2]>) {
    let key = [0, 1, -2][rng.below(3) as usize];
    let voices = 2 + rng.below(2) as usize;
    let pitch = |rng: &mut Rng| {
        let (letter, octave) = [("f", "'"), ("g", "'"), ("f", "''")][rng.below(3) as usize];
        let alter = ["f", "", "s"][rng.below(3) as usize];
        format!("{letter}{alter}{octave}")
    };
    let mut out = Vec::new();
    for _ in 0..voices {
        // (pitches, eighths, tied to the next); empty pitches for a rest.
        let mut events: Vec<(Vec<String>, u32, bool)> = Vec::new();
        for _ in 0..2 {
            let mut left = 8;
            while left > 0 {
                let len = [1, 2, 4][rng.below(3) as usize].min(left);
                left -= len;
                let carried = events.last().filter(|e| e.2).map(|e| e.0.clone());
                let heads = match carried {
                    Some(h) => h,
                    None if rng.below(7) == 0 => Vec::new(),
                    None => {
                        let mut h = vec![pitch(rng)];
                        if rng.below(3) == 0 {
                            let p = pitch(rng);
                            if !h.contains(&p) {
                                h.push(p);
                            }
                        }
                        h
                    }
                };
                let tie = !heads.is_empty() && rng.below(4) == 0;
                events.push((heads, len, tie));
            }
        }
        if let Some(last) = events.last_mut() {
            last.2 = false;
        }
        let mut bars = [String::new(), String::new()];
        let mut at = 0;
        for (heads, len, tie) in &events {
            let dur = 8 / len;
            let text = match heads.len() {
                0 => format!("r{dur}"),
                1 => format!("{}{dur}", heads[0]),
                _ => format!("<{}>{dur}", heads.join(" ")),
            };
            bars[(at / 8) as usize].push_str(&format!("{text}{} ", if *tie { "~" } else { "" }));
            at += len;
        }
        out.push(bars.map(|b| b.trim_end().to_string()));
    }
    (key, out)
}

#[test]
fn a_whole_staff_reader_reads_every_pitch() {
    // A reader of the whole staff: a sign holds for its line and octave to the bar line, in
    // every voice. Every untied head either shows its alteration, or every sign at its moment
    // on its line agrees with it and the last moment with signs on that line before it (else
    // the key) shows one alteration, its own.
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let mut bad = Vec::new();
    for case in 0..3000 {
        let (key, voices) = reader_case(&mut rng);
        let piece = build(Spec {
            time: "4/4",
            staves: vec![(Clef::Treble, key)],
            voices: (0..voices.len()).map(|v| (0, Some(v as u8 + 1))).collect(),
            bars: (0..2).map(|m| voices.iter().map(|b| b[m].as_str()).collect()).collect(),
            pickup: false,
        });
        let n = notate(&piece);
        let key_alters = key_alters(KeySig { fifths: key });
        for (m, measure) in piece.measures.iter().enumerate() {
            let mut heads: Vec<ReadHead> = Vec::new();
            for (v, vm) in measure.voices.iter().enumerate() {
                for (e, en) in vm.events.iter().zip(&n.measures[m].voices[v].events) {
                    let (EventKind::Chord(hs), Item::Chord(hn)) = (&e.kind, &en.item) else { continue };
                    for (h, p) in hs.iter().zip(hn) {
                        let Some(pitch) = h.pitch() else { continue };
                        heads.push((e.onset, (pitch.octave, pitch.step), pitch.alter, p.accidental.map(alter_of), p.tied, v));
                    }
                }
            }
            for &(t, slot, alter, sign, tied, v) in &heads {
                if tied {
                    continue;
                }
                let read = match sign {
                    Some(a) => Some(a),
                    None => {
                        let here = heads.iter().filter(|h| h.0 == t && h.1 == slot).filter_map(|h| h.3);
                        let before = heads.iter().filter(|h| h.0 < t && h.1 == slot && h.3.is_some()).map(|h| h.0).max();
                        let mut shown: Vec<i8> = match before {
                            Some(t0) => heads.iter().filter(|h| h.0 == t0 && h.1 == slot).filter_map(|h| h.3).collect(),
                            None => vec![key_alters[usize::from(slot.1)]],
                        };
                        shown.extend(here);
                        shown.sort_unstable();
                        shown.dedup();
                        (shown.len() == 1).then(|| shown[0])
                    }
                };
                if read != Some(alter) {
                    bad.push(format!(
                        "case {case} key {key} bar {} voice {} at {t:?}: {slot:?} alter {alter} read as {read:?}\n  {voices:?}",
                        m + 1,
                        v + 1
                    ));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} misread heads, e.g.:\n{}", bad.len(), bad[..bad.len().min(5)].join("\n"));
}

#[test]
fn grace_notes_come_before_their_main_note() {
    let n = notate(&single("4/4", Clef::Treble, 0, &["\\grace { fs'16 } f'4 f'4 r2"]));
    assert_eq!(signs(&n, 0, 0), ["#", "n", "-"]);
}

#[test]
fn clef_changes_inside_a_measure_set_the_positions_of_later_events() {
    // Zero remaining grace time puts the change at the principal, after the grace.
    let mut piece = build(Spec {
        time: "4/4",
        staves: vec![(Clef::Treble, 0), (Clef::Bass, 0)],
        voices: vec![(0, None), (1, None)],
        bars: vec![vec!["c'4 c'4 \\grace { d'8 } c'4 c'4", "c'4 c'4 c'4 c'4"]],
        pickup: false,
    });
    piece.measures[0].clef_changes = vec![ClefChange { staff: 0, onset: q(1, 2), grace_before: Frac::ZERO, clef: Clef::Bass }];
    let n = notate(&piece);
    let pos = |v: usize| -> Vec<i32> { n.measures[0].voices[v].events.iter().map(|e| heads(e)[0].pos).collect() };
    assert_eq!(pos(0), vec![-6, -6, -5, 6, 6]);
    assert_eq!(pos(1), vec![6, 6, 6, 6]);
    // Stems follow the new positions (c' on the bass staff's ledger line points down).
    assert_eq!(stems(&n, 0, 0), "uuudd");
    // The staff's clef at the measure start stays the entering one.
    assert_eq!(n.measures[0].staves[0].clef, Clef::Treble);
    // Moving the change before the grace places both under the new clef.
    piece.measures[0].clef_changes[0].grace_before = q(1, 8);
    let n = notate(&piece);
    assert_eq!(heads(&n.measures[0].voices[0].events[2])[0].pos, 7);
}

/// Marks the events `first` and `first + 1` of measure 0, voice 0 as a two-note tremolo.
fn tremolo_pair(piece: &mut Piece, first: usize, division: u32) {
    let evs = &mut piece.measures[0].voices[0].events;
    evs[first].marks.push(Mark::TremoloPair { division, start: true });
    evs[first + 1].marks.push(Mark::TremoloPair { division, start: false });
}

#[test]
fn two_note_tremolos_are_beamed_to_each_other_alone() {
    // Shown eighths: never beamed with the eighths around them; three beams for a 32nd
    // tremolo, one direction for both stems.
    let mut piece = single("4/4", Clef::Treble, 0, &["c'8 c'8 a'8 c''8 c''8 d''8 r4"]);
    tremolo_pair(&mut piece, 2, 32);
    let n = notate(&piece);
    let v = voice0(&n, 0);
    assert_eq!(groups(&n, 0), vec![vec![0, 1], vec![2, 3], vec![4, 5]]);
    let g = &v.beams[1];
    assert!(g.tremolo && !g.grace);
    assert_eq!(g.counts, vec![3, 3]);
    assert_eq!(g.segments.iter().map(|s| (s.level, s.first, s.last)).collect::<Vec<_>>(), vec![(1, 2, 3), (2, 2, 3), (3, 2, 3)]);
    assert_eq!(v.events[2].stem, v.events[3].stem);
    assert!(!v.beams[0].tremolo && !v.beams[2].tremolo);

    // Halves: one direction from the outer heads (d'' f'' down, c' e' up).
    let mut piece = single("4/4", Clef::Treble, 0, &["d''2 f''2"]);
    tremolo_pair(&mut piece, 0, 16);
    let n = notate(&piece);
    assert_eq!(stems(&n, 0, 0), "dd");
    assert_eq!(voice0(&n, 0).beams[0].counts, vec![2, 2]);
    let mut piece = single("4/4", Clef::Treble, 0, &["c'2 e'2"]);
    tremolo_pair(&mut piece, 0, 16);
    assert_eq!(stems(&notate(&piece), 0, 0), "uu");

    // Wholes stay stemless; the group still exists for the beams between the heads.
    let mut piece = single("2/1", Clef::Treble, 0, &["a'1 c''1"]);
    tremolo_pair(&mut piece, 0, 16);
    let n = notate(&piece);
    assert_eq!(stems(&n, 0, 0), "..");
    assert_eq!(groups(&n, 0), vec![vec![0, 1]]);

    // Beams of a two-note tremolo from its division, at least one.
    assert_eq!(tremolo_beams(8), 1);
    assert_eq!(tremolo_beams(16), 2);
    assert_eq!(tremolo_beams(32), 3);
    assert_eq!(tremolo_beams(4), 1);
}

#[test]
fn key_signatures_and_cancellations() {
    let pos = |v: Vec<KeyAccidental>| v.iter().map(|k| k.pos).collect::<Vec<_>>();
    assert_eq!(pos(key_signature(Clef::Treble, KeySig { fifths: 7 })), vec![4, 1, 5, 2, -1, 3, 0]);
    assert_eq!(pos(key_signature(Clef::Treble, KeySig { fifths: -3 })), vec![0, 3, -1]);
    assert_eq!(pos(key_signature(Clef::Bass, KeySig { fifths: 2 })), vec![2, -1]);
    assert_eq!(pos(key_signature(Clef::Alto, KeySig { fifths: -2 })), vec![-1, 2]);
    assert_eq!(pos(key_signature(Clef::Tenor, KeySig { fifths: 4 })), vec![-2, 2, -1, 3]);
    assert_eq!(pos(key_signature(Clef::Tenor, KeySig { fifths: -2 })), vec![1, 4]);
    // A percussion clef on a pitched staff prints the key as an alto clef does (LilyPond 2.26:
    // the same extents for one to seven sharps and flats).
    for fifths in -7..=7 {
        assert_eq!(key_signature(Clef::Percussion, KeySig { fifths }), key_signature(Clef::Alto, KeySig { fifths }), "{fifths}");
    }
    assert_eq!(pos(key_signature(Clef::Percussion, KeySig { fifths: 1 })), vec![3]);
    assert_eq!(pos(key_cancellation(Clef::Percussion, KeySig { fifths: 3 }, KeySig { fifths: 0 })), vec![3, 0, 4]);
    // D major to G major cancels C sharp only; B flat major to F major cancels E flat.
    let cancel =
        |a, b| pos(key_cancellation(Clef::Treble, KeySig { fifths: a }, KeySig { fifths: b }));
    assert_eq!(cancel(2, 1), vec![1]);
    assert_eq!(cancel(-2, -1), vec![3]);
    assert_eq!(cancel(2, -1), vec![4, 1]);
    assert_eq!(cancel(3, 0), vec![4, 1, 5]);
    assert!(cancel(1, 3).is_empty());

    // Through notate: the key change of measure 2 cancels with the previous key.
    let mut piece = single("4/4", Clef::Treble, 2, &["R1", "R1"]);
    piece.measures[1].staves[0].key = KeySig { fifths: -1 };
    piece.measures[1].staves[0].key_change = true;
    let n = notate(&piece);
    assert!(n.measures[0].staves[0].key_cancellation.is_empty());
    assert_eq!(n.measures[1].staves[0].key_cancellation.len(), 2);
    assert_eq!(n.measures[1].staves[0].key_signature.len(), 1);
}

// ------------------------------------------------------------------------------------------
// Stems
// ------------------------------------------------------------------------------------------

#[test]
fn single_voice_stems() {
    // Above the middle line down, below up, whole notes none.
    let n = notate(&single("4/4", Clef::Treble, 0, &["c''4 a'4 g'2", "b'1"]));
    assert_eq!(stems(&n, 0, 0), "duu");
    assert_eq!(stems(&n, 1, 0), ".");
    // Chords: the farthest head decides; equal extremes: the majority.
    let n = notate(&single(
        "4/4",
        Clef::Treble,
        0,
        &["<g' d''>4 <e' g''>4 <a' c'' e''>4 <g' b' d''>4"],
    ));
    // g'(-2) d''(+2): equal, no majority, neutral with neighbours down/... -> down.
    assert_eq!(stems(&n, 0, 0), "dddd");
    let n =
        notate(&single("4/4", Clef::Treble, 0, &["<e' a' c''>4 <f' d''>4 <c' e'>4 <a' c'' e''>4"]));
    // e'(-4) a'(-1) c''(+1): -4 farthest -> up. f'(-3) d''(+2) -> up. c' e' -> up.
    assert_eq!(stems(&n, 0, 0), "uuud");
    let n = notate(&single("4/4", Clef::Treble, 0, &["<g' b' d''>4 <a' d'' f''>4 <g' d'' f''>2"]));
    // g'(-2) b'(0) d''(+2): balanced -> neutral; then a'(-1) d''(+2) f''(+4) down.
    assert_eq!(stems(&n, 0, 0), "ddd");
    let n = notate(&single("4/4", Clef::Treble, 0, &["<g' a' d''>2 <g' c'' d''>2"]));
    // Equal extremes (-2, +2): two heads below -> up; two heads above -> down.
    assert_eq!(stems(&n, 0, 0), "ud");
}

#[test]
fn middle_line_stems_follow_up_stems_around_them() {
    // Down by default (LilyPond); up between up stems in the same bar (this engraver's context rule).
    let n = notate(&single(
        "4/4",
        Clef::Treble,
        0,
        &["a'4 b'4 a'4 b'4", "c''4 b'4 a'4 r4", "g'4 b'4 b'4 a'4", "b'2 b'2"],
    ));
    assert_eq!(stems(&n, 0, 0), "uuud");
    assert_eq!(stems(&n, 1, 0), "ddu.");
    assert_eq!(stems(&n, 2, 0), "uuuu");
    assert_eq!(stems(&n, 3, 0), "dd");
    // Rests in between do not block the context.
    let n = notate(&single("4/4", Clef::Treble, 0, &["a'4 r4 b'4 g'4"]));
    assert_eq!(stems(&n, 0, 0), "u.uu");
}

#[test]
fn voice_roles_and_branches_force_stems() {
    let piece = build(Spec {
        time: "4/4",
        staves: vec![(Clef::Treble, 0)],
        voices: vec![(0, Some(1)), (0, Some(2))],
        bars: vec![vec!["c'4 d'4 g''4 a''8 b''8", "g''4 f''4 c'4 d'8 e'8"]],
        pickup: false,
    });
    let n = notate(&piece);
    assert_eq!(stems(&n, 0, 0), "uuuuu");
    assert_eq!(stems(&n, 0, 1), "ddddd");
    assert_eq!(n.measures[0].voices[0].beams[0].dir, Dir::Up);
    assert_eq!(n.measures[0].voices[1].beams[0].dir, Dir::Down);
    // In-bar polyphony: branch 1 up, branch 2 down, outside the branches as a single voice.
    let n =
        notate(&single("4/4", Clef::Treble, 0, &["c'4 << { c'4 d'4 } \\\\ { g''4 f''4 } >> c''4"]));
    assert_eq!(stems(&n, 0, 0), "uuuddd");
    let v = voice0(&n, 0);
    assert_eq!(v.events[1].voice_dir, Some(Dir::Up));
    assert_eq!(v.events[3].voice_dir, Some(Dir::Down));
    assert_eq!(v.events[0].voice_dir, None);
    // Roles 3 and 4 like 1 and 2; grace notes in a voice follow the voice, not the grace rule.
    let piece = build(Spec {
        time: "2/4",
        staves: vec![(Clef::Bass, 0)],
        voices: vec![(0, Some(3)), (0, Some(4))],
        bars: vec![vec!["c4 r4", "\\grace { e16 f16 } g4 r8 a8"]],
        pickup: false,
    });
    let n = notate(&piece);
    assert_eq!(stems(&n, 0, 0), "u.");
    assert_eq!(stems(&n, 0, 1), "ddd.d");
    assert_eq!(n.measures[0].voices[1].beams[0].dir, Dir::Down);
    assert!(n.measures[0].voices[1].beams[0].grace);
    assert_eq!(rest(&n.measures[0].voices[0].events[1]).pos, 4);
    assert_eq!(rest(&n.measures[0].voices[1].events[3]).pos, -4);
}

#[test]
fn grace_notes_stem_up_and_beam_together() {
    let n = notate(&single(
        "4/4",
        Clef::Treble,
        0,
        &["\\grace { g''16 a''16 } c''8 d''8 \\grace { e''16 } c''8 d''8 c''2"],
    ));
    let v = voice0(&n, 0);
    assert_eq!(stems(&n, 0, 0), "uudduddd");
    // Grace group [0 1]; the main eighths fill the half bar and keep one beam over the grace.
    assert_eq!(groups(&n, 0), vec![vec![0, 1], vec![2, 3, 5, 6]]);
    assert!(v.beams[0].grace && !v.beams[1].grace);
}

#[test]
fn beamed_groups_take_one_direction() {
    // The farthest head decides for the whole group: g' a' b' f'' -> f'' (+4) is farther than
    // g' (-2) -> down.
    let n = notate(&single("4/4", Clef::Treble, 0, &["g'8 a'8 b'8 f''8 e'8 f'8 g'8 d''8"]));
    assert_eq!(stems(&n, 0, 0), "dddduuuu");
    // Equally far (d' -5, a'' +5): majority of the stems' own wishes (3 down, 1 up) -> down.
    let n = notate(&single("4/4", Clef::Treble, 0, &["d'8 c''8 d''8 a''8 r2"]));
    assert_eq!(stems(&n, 0, 0), "dddd.");
}

// ------------------------------------------------------------------------------------------
// Beams
// ------------------------------------------------------------------------------------------

/// Beam groups per meter (event indices). Every bar agrees with LilyPond 2.26 (a grob dump of
/// each beam's stems) except the bars whose comment names LilyPond's grouping (2/4, 2/2 and 3/2
/// with sixteenths, 7/8), which follow Gould on purpose.
pub const BEAM_CASES: &[(&str, &str, &[&[usize]])] = &[
    // 4/4: eighths by half bar, never across the middle, wherever the group starts.
    ("4/4", "c''8 c''8 c''8 c''8 c''8 c''8 c''8 c''8", &[&[0, 1, 2, 3], &[4, 5, 6, 7]]),
    ("4/4", "c''8 c''8 c''8 r8 c''8 c''8 c''8 c''8", &[&[0, 1, 2], &[4, 5, 6, 7]]),
    ("4/4", "c''4. c''8 c''8 c''8 c''4", &[&[2, 3]]),
    ("4/4", "c''4 c''8 c''8 c''8 c''8 c''4", &[&[1, 2], &[3, 4]]),
    ("4/4", "c''8 c''4 c''8 c''8 c''4 c''8", &[]),
    ("4/4", "c''8 c''4 c''8 c''8 c''8 c''4", &[&[3, 4]]),
    ("4/4", "c''8 c''8 c''8 c''8 c''8 c''8 c''4", &[&[0, 1, 2, 3], &[4, 5]]),
    ("4/4", "c''8 c''8 c''4 c''8 c''8 c''8 c''8", &[&[0, 1], &[3, 4, 5, 6]]),
    // After a rest the remaining eighths of the half bar are one group.
    ("4/4", "r8 c''8 c''8 c''8 c''4 c''4", &[&[1, 2, 3]]),
    ("4/4", "r8 c''8 c''8 c''8 r8 c''8 c''8 c''8", &[&[1, 2, 3], &[5, 6, 7]]),
    ("4/4", "c''2 r8 c''8 c''8 c''8", &[&[2, 3, 4]]),
    ("4/4", "r8 c''8 c''8 c''4. c''4", &[&[1, 2]]),
    ("4/4", "r4 c''8 c''8 c''8 c''8 c''4", &[&[1, 2], &[3, 4]]),
    ("4/4", "c''8 r8 c''8 c''8 c''8 r8 c''8 c''8", &[&[2, 3], &[6, 7]]),
    // Sixteenths by the beat; a beat with sixteenths is a group of its own.
    ("4/4", "c''16 c''16 c''16 c''16 c''16 c''16 c''16 c''16 c''2", &[&[0, 1, 2, 3], &[4, 5, 6, 7]]),
    ("4/4", "c''8. c''16 c''8. c''16 c''16 c''8. c''8 c''8", &[&[0, 1], &[2, 3], &[4, 5], &[6, 7]]),
    ("4/4", "c''8 c''16 c''16 c''8 c''8 c''2", &[&[0, 1, 2], &[3, 4]]),
    ("4/4", "c''8 c''8 c''8 c''16 c''16 c''2", &[&[0, 1], &[2, 3, 4]]),
    ("4/4", "c''8 c''8. c''16 c''8 c''2", &[&[0, 1, 2, 3]]),
    ("4/4", "r16 c''16 c''16 c''16 c''4 c''2", &[&[1, 2, 3]]),
    ("4/4", "c''32 c''32 c''32 c''32 c''32 c''32 c''32 c''32 c''4 c''2", &[&[0, 1, 2, 3, 4, 5, 6, 7]]),
    // Tuplets: one of a beat or longer on its own; a smaller one joins its beat.
    ("4/4", "\\tuplet 3/2 { c''8 c''8 c''8 } c''8 c''8 \\tuplet 3/2 { c''8 c''8 c''8 } \\tuplet 3/2 { c''8 c''8 c''8 }", &[&[0, 1, 2], &[3, 4], &[5, 6, 7], &[8, 9, 10]]),
    ("4/4", "\\tuplet 3/2 { c''8 c''8 r8 } c''4 c''2", &[&[0, 1]]),
    ("4/4", "c''8 c''8 \\tuplet 3/2 { c''8 c''8 c''8 } c''2", &[&[0, 1], &[2, 3, 4]]),
    ("4/4", "c''8 \\tuplet 3/2 { c''16 c''16 c''16 } c''8 \\tuplet 3/2 { c''16 c''16 c''16 } c''2", &[&[0, 1, 2, 3], &[4, 5, 6, 7]]),
    ("4/4", "c''16 c''16 \\tuplet 3/2 { c''16 c''16 c''16 } c''4 c''2", &[&[0, 1, 2, 3, 4]]),
    // 3/4: eighths across the bar, wherever they start; a beat with sixteenths on its own.
    ("3/4", "c''8 c''8 c''8 c''8 c''8 c''8", &[&[0, 1, 2, 3, 4, 5]]),
    ("3/4", "c''4 c''8 c''8 c''8 c''8", &[&[1, 2, 3, 4]]),
    ("3/4", "c''8 c''8 c''8 c''8 c''4", &[&[0, 1, 2, 3]]),
    ("3/4", "r8 c''8 c''8 c''8 c''8 c''8", &[&[1, 2, 3, 4, 5]]),
    ("3/4", "c''4 r8 c''8 c''8 c''8", &[&[2, 3, 4]]),
    ("3/4", "c''4. c''8 c''8 c''8", &[&[1, 2, 3]]),
    ("3/4", "c''8 c''8 c''4 c''8 c''8", &[&[0, 1], &[3, 4]]),
    ("3/4", "c''16 c''16 c''16 c''16 c''16 c''16 c''16 c''16 c''4", &[&[0, 1, 2, 3], &[4, 5, 6, 7]]),
    ("3/4", "c''8 c''16 c''16 c''8 c''8 c''8 c''8", &[&[0, 1, 2], &[3, 4, 5, 6]]),
    ("3/4", "c''8 c''8 c''8 c''8 c''16 c''16 c''16 c''16", &[&[0, 1, 2, 3], &[4, 5, 6, 7]]),
    ("3/4", "c''8. c''16 c''8 c''8 c''8 c''8", &[&[0, 1], &[2, 3, 4, 5]]),
    ("3/4", "c''8 c''8 c''16 c''16 c''16 c''16 c''8 c''8", &[&[0, 1], &[2, 3, 4, 5], &[6, 7]]),
    ("3/4", "c''8 \\tuplet 3/2 { c''16 c''16 c''16 } c''8 c''8 c''8 c''8", &[&[0, 1, 2, 3], &[4, 5, 6, 7]]),
    // 2/4: the whole bar (Gould; LilyPond beams by the beat: [0 1] [2 3], [0 1] and [2 3]).
    ("2/4", "c''8 c''8 c''8 c''8", &[&[0, 1, 2, 3]]),
    ("2/4", "c''8 c''8 c''4", &[&[0, 1]]),
    ("2/4", "c''8 c''8 c''8 r8", &[&[0, 1, 2]]),
    ("2/4", "r8 c''8 c''8 c''8", &[&[1, 2, 3]]),
    ("2/4", "c''16 c''16 c''16 c''16 c''16 c''16 c''16 c''16", &[&[0, 1, 2, 3], &[4, 5, 6, 7]]),
    ("2/4", "c''8. c''16 c''8 c''8", &[&[0, 1], &[2, 3]]),
    ("2/4", "c''16 c''16 c''8 c''8 c''8", &[&[0, 1, 2], &[3, 4]]),
    // 2/2 and 3/2: eighths by the half-note beat, sixteenths by the quarter (LilyPond beams
    // eight sixteenths, and a half with sixteenths, under one beam).
    ("2/2", "c''8 c''8 c''8 c''8 c''8 c''8 c''8 c''8", &[&[0, 1, 2, 3], &[4, 5, 6, 7]]),
    ("2/2", "c''4 c''8 c''8 c''2", &[&[1, 2]]),
    ("2/2", "r8 c''8 c''8 c''8 c''2", &[&[1, 2, 3]]),
    ("2/2", "c''16 c''16 c''16 c''16 c''16 c''16 c''16 c''16 c''2", &[&[0, 1, 2, 3], &[4, 5, 6, 7]]),
    ("2/2", "c''8 c''16 c''16 c''8 c''8 c''2", &[&[0, 1, 2], &[3, 4]]),
    ("3/2", "c''8 c''8 c''8 c''8 c''2 c''8 c''8 c''8 c''8", &[&[0, 1, 2, 3], &[5, 6, 7, 8]]),
    ("3/2", "r8 c''8 c''8 c''8 c''2 c''2", &[&[1, 2, 3]]),
    ("3/2", "c''16 c''16 c''16 c''16 c''16 c''16 c''16 c''16 c''1", &[&[0, 1, 2, 3], &[4, 5, 6, 7]]),
    // Compound meters by the dotted beat, sixteenths too.
    ("3/8", "c''8 c''8 c''8", &[&[0, 1, 2]]),
    ("3/8", "r8 c''8 c''8", &[&[1, 2]]),
    ("3/8", "c''16 c''16 c''16 c''16 c''16 c''16", &[&[0, 1, 2, 3, 4, 5]]),
    ("3/8", "c''8. c''16 c''8", &[&[0, 1, 2]]),
    ("3/8", "c''32 c''32 c''32 c''32 c''32 c''32 c''32 c''32 c''32 c''32 c''32 c''32", &[&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]]),
    ("6/8", "c''8 c''8 c''8 c''8 c''8 c''8", &[&[0, 1, 2], &[3, 4, 5]]),
    ("6/8", "c''4 c''8 c''8 c''8 c''8", &[&[2, 3, 4]]),
    ("6/8", "c''16 c''16 c''16 c''16 c''16 c''16 c''8 c''8 c''8", &[&[0, 1, 2, 3, 4, 5], &[6, 7, 8]]),
    ("6/8", "c''8. c''16 c''8 c''4.", &[&[0, 1, 2]]),
    ("6/8", "c''8 c''8 c''8 c''8 r8 c''8", &[&[0, 1, 2]]),
    ("6/8", "r8 c''8 c''8 r8 c''8 c''8", &[&[1, 2], &[4, 5]]),
    ("6/8", "\\tuplet 2/3 { c''8 c''8 } c''8 c''8 c''8", &[&[0, 1], &[2, 3, 4]]),
    ("9/8", "c''8 c''8 c''8 c''8 c''8 c''8 c''8 c''8 c''8", &[&[0, 1, 2], &[3, 4, 5], &[6, 7, 8]]),
    ("9/8", "c''16 c''16 c''16 c''16 c''16 c''16 c''4. c''8 c''4", &[&[0, 1, 2, 3, 4, 5]]),
    ("12/8", "c''4 c''8 c''4. c''8 c''8 c''8 c''4.", &[&[3, 4, 5]]),
    ("12/8", "c''8 c''8 c''8 c''8 c''8 c''8 c''8 c''8 c''8 c''8 c''8 c''8", &[&[0, 1, 2], &[3, 4, 5], &[6, 7, 8], &[9, 10, 11]]),
    // Irregular meters by their groups (LilyPond leaves 7/8 unbeamed).
    ("5/8", "c''8 c''8 c''8 c''8 c''8", &[&[0, 1, 2], &[3, 4]]),
    ("5/8", "r8 c''8 c''8 c''8 c''8", &[&[1, 2], &[3, 4]]),
    ("2,3 5/8", "c''8 c''8 c''8 c''8 c''8", &[&[0, 1], &[2, 3, 4]]),
    ("7/8", "c''8 c''8 c''8 c''8 c''8 c''8 c''8", &[&[0, 1], &[2, 3], &[4, 5, 6]]),
    ("3,2,2 7/8", "c''8 c''8 c''8 c''8 c''8 c''8 c''8", &[&[0, 1, 2], &[3, 4], &[5, 6]]),
    ("2,2,3 7/8", "c''16 c''16 c''16 c''16 c''8 c''8 c''8 c''8 c''8", &[&[0, 1, 2, 3], &[4, 5], &[6, 7, 8]]),
    ("6/4", "c''8 c''8 c''8 c''8 c''8 c''8 c''2.", &[&[0, 1, 2, 3, 4, 5]]),
    ("6/4", "r8 c''8 c''8 c''8 c''8 c''8 c''2.", &[&[1, 2, 3, 4, 5]]),
    ("5/4", "c''8 c''8 c''8 c''8 c''8 c''8 c''8 c''8 c''4", &[&[0, 1], &[2, 3], &[4, 5], &[6, 7]]),
];

#[test]
fn beam_groups_per_meter() {
    for (ts, text, want) in BEAM_CASES {
        let want: Vec<Vec<usize>> = want.iter().map(|g| g.to_vec()).collect();
        assert_eq!(beams_of(ts, text), want, "{ts}: {text}");
    }
}

#[test]
fn rests_and_spacers_break_beams_and_rests_never_get_stems() {
    let n = notate(&single("4/4", Clef::Treble, 0, &["c''8 r8 c''8 c''8 c''8 s8 c''8 c''8"]));
    assert_eq!(groups(&n, 0), vec![vec![2, 3], vec![6, 7]]);
    assert_eq!(stems(&n, 0, 0), "d.ddd.dd");
}

#[test]
fn pickup_beams_count_from_the_bar_line() {
    // A 5/8 pickup in 4/4 starts at 3/8: the eighth at 1/2 begins the second half bar.
    // Sixteenths in a 3/8 pickup start at 5/8: the one at 3/4 begins beat 4.
    let piece = build(Spec {
        time: "4/4",
        staves: vec![(Clef::Treble, 0)],
        voices: vec![(0, None)],
        bars: vec![vec!["c''8 c''8 c''8 c''8 c''8"], vec!["c''1"]],
        pickup: true,
    });
    assert_eq!(groups(&notate(&piece), 0), vec![vec![1, 2, 3, 4]]);
    let piece = build(Spec {
        time: "4/4",
        staves: vec![(Clef::Treble, 0)],
        voices: vec![(0, None)],
        bars: vec![vec!["c''16 c''16 c''16 c''16 c''16 c''16"], vec!["c''1"]],
        pickup: true,
    });
    assert_eq!(groups(&notate(&piece), 0), vec![vec![0, 1], vec![2, 3, 4, 5]]);
    // Three eighths before the bar line are one group (LilyPond beams them alike).
    let piece = build(Spec {
        time: "4/4",
        staves: vec![(Clef::Treble, 0)],
        voices: vec![(0, None)],
        bars: vec![vec!["c''8 c''8 c''8"], vec!["c''1"]],
        pickup: true,
    });
    assert_eq!(groups(&notate(&piece), 0), vec![vec![0, 1, 2]]);
}

#[test]
fn beam_counts_and_beamlets() {
    let n = notate(&single(
        "4/4",
        Clef::Treble,
        0,
        &["c''8. c''16 c''16 c''8. c''8 c''16 c''16 c''16 c''8 c''16"],
    ));
    let v = voice0(&n, 0);
    let g = &v.beams;
    assert_eq!(g[0].counts, vec![1, 2]);
    // Dotted eighth + sixteenth: the beamlet points left; sixteenth + dotted eighth: right.
    assert!(g[0].segments.contains(&BeamSegment {
        level: 2,
        first: 1,
        last: 1,
        hook: Some(Hook::Left)
    }));
    assert!(g[1].segments.contains(&BeamSegment {
        level: 2,
        first: 2,
        last: 2,
        hook: Some(Hook::Right)
    }));
    // Eighth + two sixteenths: one primary, one secondary from the second note.
    assert_eq!(
        g[2].segments,
        vec![
            BeamSegment { level: 1, first: 4, last: 6, hook: None },
            BeamSegment { level: 2, first: 5, last: 6, hook: None },
        ]
    );
    // Sixteenth, eighth, sixteenth: beamlets point inwards at both ends.
    assert_eq!(
        g[3].segments,
        vec![
            BeamSegment { level: 1, first: 7, last: 9, hook: None },
            BeamSegment { level: 2, first: 7, last: 7, hook: Some(Hook::Right) },
            BeamSegment { level: 2, first: 9, last: 9, hook: Some(Hook::Left) },
        ]
    );
    // 6/8: eighth, sixteenth, eighth, sixteenth: the inner sixteenth sits on the second eighth
    // of the beat (starts a unit) and points right.
    let n = notate(&single("6/8", Clef::Treble, 0, &["c''8 c''16 c''8 c''16 c''4."]));
    let g = &voice0(&n, 0).beams[0];
    assert!(g.segments.contains(&BeamSegment {
        level: 2,
        first: 1,
        last: 1,
        hook: Some(Hook::Right)
    }));
    assert!(g.segments.contains(&BeamSegment {
        level: 2,
        first: 3,
        last: 3,
        hook: Some(Hook::Left)
    }));
    // Neighbours with more beams win: sixteenth, thirty-second, eighth -> the 32nd's beamlet
    // points to the sixteenth.
    let n = notate(&single("2/4", Clef::Treble, 0, &["c''16 c''32 c''32 c''8 c''4"]));
    let g = &voice0(&n, 0).beams[0];
    assert_eq!(g.counts, vec![2, 3, 3, 1]);
    assert!(g.segments.contains(&BeamSegment { level: 3, first: 1, last: 2, hook: None }));
    let n = notate(&single("2/4", Clef::Treble, 0, &["c''16 c''32 c''8 c''32 c''4"]));
    let g = &voice0(&n, 0).beams[0];
    assert_eq!(g.counts, vec![2, 3, 1, 3]);
    assert!(g.segments.contains(&BeamSegment {
        level: 3,
        first: 1,
        last: 1,
        hook: Some(Hook::Left)
    }));
    assert!(g.segments.contains(&BeamSegment {
        level: 2,
        first: 3,
        last: 3,
        hook: Some(Hook::Left)
    }));
    // Equal neighbours: a 32nd starting a sixteenth unit points right, one ending it left.
    let n = notate(&single("2/4", Clef::Treble, 0, &["c''16 c''32 c''16 c''32 c''16 c''4"]));
    let g = &voice0(&n, 0).beams[0];
    assert!(g.segments.contains(&BeamSegment {
        level: 3,
        first: 1,
        last: 1,
        hook: Some(Hook::Right)
    }));
    assert!(g.segments.contains(&BeamSegment {
        level: 3,
        first: 3,
        last: 3,
        hook: Some(Hook::Left)
    }));
}

// ------------------------------------------------------------------------------------------
// Tuplets
// ------------------------------------------------------------------------------------------

#[test]
fn tuplet_brackets_and_sides() {
    let n = notate(&single(
        "4/4",
        Clef::Treble,
        0,
        &["\\tuplet 3/2 { c''8 d''8 e''8 } \\tuplet 3/2 { c''8 r8 e''8 } \\tuplet 3/2 { e'4 f'4 g'4 }", "\\tuplet 3/2 { c''4 d''4 e''4 } \\tuplet 3/2 { a'4 b'4 c''4 }"],
    ));
    let t = &voice0(&n, 0).tuplets;
    // Beamed exactly: no bracket, number on the beam side (stems down: below).
    assert_eq!(t[0], TupletNotation { number: 3, bracket: false, side: Dir::Down });
    // A rest breaks the beam: bracket.
    assert_eq!(t[1], TupletNotation { number: 3, bracket: true, side: Dir::Down });
    // Unbeamed quarters, stems up: above.
    assert_eq!(t[2], TupletNotation { number: 3, bracket: true, side: Dir::Up });
    let t = &voice0(&n, 1).tuplets;
    assert_eq!(t[0].side, Dir::Down);
    // Mixed stems (a' up, b' and c'' down): the majority side, as LilyPond.
    assert_eq!(stems(&n, 1, 0), "dddudd");
    assert_eq!(t[1].side, Dir::Down);
    // As many up as down, or no stems at all: above.
    let n = notate(&single(
        "4/4",
        Clef::Treble,
        0,
        &["\\tuplet 3/2 { g'4 c''4 r4 } \\tuplet 3/2 { r2 r4 }"],
    ));
    let t = &voice0(&n, 0).tuplets;
    assert_eq!(t[0], TupletNotation { number: 3, bracket: true, side: Dir::Up });
    assert_eq!(t[1], TupletNotation { number: 3, bracket: true, side: Dir::Up });
    // A tuplet longer than a beat is beamed by beat inside, so it needs its bracket.
    let n = notate(&single("4/4", Clef::Treble, 0, &["\\tuplet 3/2 { c''8 c''8 c''8 c''8 c''8 c''8 } \\tuplet 6/4 { c''16 c''16 c''16 c''16 c''16 c''16 } c''4"]));
    let v = voice0(&n, 0);
    assert_eq!(groups(&n, 0), vec![vec![0, 1, 2], vec![3, 4, 5], vec![6, 7, 8, 9, 10, 11]]);
    assert_eq!(v.tuplets[0], TupletNotation { number: 3, bracket: true, side: Dir::Down });
    assert_eq!(v.tuplets[1], TupletNotation { number: 6, bracket: false, side: Dir::Down });
    // A tuplet smaller than the beat joins the beat's beam, so it needs its bracket; a
    // tuplet of a whole beat keeps its own beam and goes without.
    let n = notate(&single("4/4", Clef::Treble, 0, &["c''8 \\tuplet 3/2 { c''16 c''16 c''16 } \\tuplet 3/2 { c''8 c''8 c''8 } c''2"]));
    let v = voice0(&n, 0);
    assert_eq!(groups(&n, 0), vec![vec![0, 1, 2, 3], vec![4, 5, 6]]);
    assert!(v.tuplets[0].bracket);
    assert!(!v.tuplets[1].bracket);
    // In a lower voice: below, whatever the stems.
    let piece = build(Spec {
        time: "2/4",
        staves: vec![(Clef::Treble, 0)],
        voices: vec![(0, Some(2))],
        bars: vec![vec!["\\tuplet 3/2 { c'8 d'8 e'8 } r4"]],
        pickup: false,
    });
    assert_eq!(notate(&piece).measures[0].voices[0].tuplets[0].side, Dir::Down);
}

// ------------------------------------------------------------------------------------------
// Rests
// ------------------------------------------------------------------------------------------

fn rest(e: &EventNotation) -> RestNotation {
    match &e.item {
        Item::Rest(r) | Item::MeasureRest(r) => *r,
        other => panic!("not a rest: {other:?}"),
    }
}

#[test]
fn rest_positions() {
    let n = notate(&single("4/4", Clef::Treble, 0, &["r2 r4 r8 r16 r16", "R1", "r1"]));
    let v = voice0(&n, 0);
    assert_eq!(v.events.iter().map(|e| rest(e).pos).collect::<Vec<_>>(), vec![0, 0, 0, 0, 0]);
    assert_eq!(rest(&voice0(&n, 1).events[0]), RestNotation { glyph: 0, pos: 2, fixed: false });
    assert_eq!(rest(&voice0(&n, 2).events[0]), RestNotation { glyph: 0, pos: 2, fixed: false });
    // Whole-bar rests: a whole rest in 3/4, a breve rest in 4/2; never dotted.
    let n = notate(&single("3/4", Clef::Treble, 0, &["R2."]));
    assert_eq!(rest(&voice0(&n, 0).events[0]).glyph, 0);
    assert_eq!(voice0(&n, 0).events[0].dots, 0);
    let n = notate(&single("4/2", Clef::Treble, 0, &["R\\breve"]));
    assert_eq!(rest(&voice0(&n, 0).events[0]).glyph, -1);

    // Voices: two spaces towards the voice's side; whole rests hang from the outer lines.
    let piece = build(Spec {
        time: "4/4",
        staves: vec![(Clef::Treble, 0)],
        voices: vec![(0, Some(1)), (0, Some(2))],
        bars: vec![vec!["r2 r4 r8 r8", "r2 r4 r8 r8"], vec!["R1", "R1"]],
        pickup: false,
    });
    let n = notate(&piece);
    let pos = |m: usize, v: usize| {
        n.measures[m].voices[v].events.iter().map(|e| rest(e).pos).collect::<Vec<_>>()
    };
    assert_eq!(pos(0, 0), vec![4, 4, 4, 4]);
    assert_eq!(pos(0, 1), vec![-4, -4, -4, -4]);
    assert_eq!(pos(1, 0), vec![4]);
    assert_eq!(pos(1, 1), vec![-4]);
    // In-bar polyphony: the same by branch.
    let n = notate(&single("4/4", Clef::Treble, 0, &["<< { r2 c''2 } \\\\ { e'2 r2 } >>"]));
    assert_eq!(rest(&voice0(&n, 0).events[0]).pos, 4);
    assert_eq!(rest(&voice0(&n, 0).events[3]).pos, -4);
}

// ------------------------------------------------------------------------------------------
// Whole-piece behaviour
// ------------------------------------------------------------------------------------------

#[test]
fn notate_is_notate_measure_in_a_loop() {
    let piece = single("4/4", Clef::Treble, 1, &["c''4 fs''4 f''2~", "f''4 f''4 e''2", "R1"]);
    let all = notate(&piece);
    let mut state = CarryState::default();
    for i in 0..piece.measures.len() {
        let (m, next) = notate_measure(&piece, i, &state);
        assert_eq!(m, all.measures[i]);
        // The same measure with the same entering state gives the same result (cacheable).
        assert_eq!(notate_measure(&piece, i, &state).0, m);
        state = next;
    }
    // The tie from measure 1 makes the first f'' of measure 2 silent and the second print.
    assert_eq!(signs(&all, 1, 0), ["-", "n", "-"]);
    // Out of range: empty.
    let (m, s) = notate_measure(&piece, 99, &CarryState::default());
    assert!(m.voices.is_empty() && s == CarryState::default());
}

#[test]
fn drum_staves_print_no_accidentals_or_key() {
    let mut piece = single("4/4", Clef::Percussion, 0, &["c'4 cs'4 c'4 c'4"]);
    piece.staves[0].kind = StaffKind::Drum;
    let n = notate(&piece);
    assert_eq!(signs(&n, 0, 0), ["-", "-", "-", "-"]);
    assert!(n.measures[0].staves[0].key_signature.is_empty());
}

#[test]
fn notation_of_a_large_piece_is_fast() {
    let bars: Vec<&str> = (0..400)
        .map(|i| match i % 4 {
            0 => "c''8 d''8 e''8 f''8 g''16 a''16 b''16 c'''16 <c'' e'' g''>4",
            1 => "\\tuplet 3/2 { c''8 d''8 e''8 } fs''8. g''16 r8 a''8 bf''4",
            2 => "<< { c''4 d''4 e''2 } \\\\ { a'8 g'8 f'4 e'2 } >>",
            _ => "R1",
        })
        .collect();
    let piece = single("4/4", Clef::Treble, -2, &bars);
    let start = std::time::Instant::now();
    let n = notate(&piece);
    assert_eq!(n.measures.len(), 400);
    // Debug builds included; the per-measure cost must stay far below a frame.
    assert!(start.elapsed().as_millis() < 500, "{:?}", start.elapsed());
}

/// Stem cases for the LilyPond comparison (treble, 4/4).
const STEM_CASES: &[&str] = &[
    "a'4 b'4 a'4 b'4",
    "c''4 b'4 a'4 r4",
    "g'4 b'4 b'4 a'4",
    "<g' d''>4 <e' g''>4 <a' c'' e''>4 <g' b' d''>4",
    "<e' a' c''>4 <f' d''>4 <c' e'>4 <a' c'' e''>4",
    "<g' a' d''>2 <g' c'' d''>2",
    "g'8 a'8 b'8 f''8 e'8 f'8 g'8 d''8",
    "d'8 c''8 d''8 a''8 r2",
    "b'8 b'8 b'8 b'8 a'8 b'8 c''8 b'8",
    "e'8 b'8 e''8 b'8 c''4 g'4",
    "a''4 c'''4 c'4 a4",
    "\\grace { g''16 a''16 } c''8 d''8 \\grace { e''16 } c''8 d''8 c''2",
];

/// Accidental cases: one piece in G major (4/4), so ties run over the bar lines. `<c' cs'>2 c'2`
/// differs from LilyPond on purpose: we print natural, sharp, natural; LilyPond only the sharp.
const ACC_CASES: &[&str] = &[
    "fs'4 f'4 f'4 fs'4",
    "f'4 fs'4 c'4 cs'4",
    "cs'4 cs''4 c''4 cs'4",
    "cs''4 c''?4 c''!4 cs''4",
    "fss'4 fs'4 f'4 bff'4",
    "bff'4 bf'4 r2",
    "<c' cs'>2 c'2",
    "r2 fs'2~",
    "fs'4 fs'4 f'4 fs'4",
    "<cs'~ es'>2 <cs' es'>2",
    "\\grace { gs'16 } g'4 g'4 r2",
    "gs'2~ gs'4 gs'4",
    "f'2~ f'2~",
    "f'4 f'4 fs'?4 fs'!4",
];

/// Tuplet cases (4/4).
const TUPLET_CASES: &[&str] = &[
    "\\tuplet 3/2 { c''8 d''8 e''8 } \\tuplet 3/2 { c''8 r8 e''8 } \\tuplet 3/2 { e'4 f'4 g'4 }",
    "\\tuplet 3/2 { c''4 d''4 e''4 } \\tuplet 3/2 { a'4 b'4 c''4 }",
    "\\tuplet 3/2 { e'8 f'8 g'8 } \\tuplet 3/2 { c''8 g'8 c''8 } \\tuplet 3/2 { g''4 f'4 e'4 }",
    "\\tuplet 5/4 { c''16 d''16 e''16 f''16 g''16 } c''4 \\tuplet 3/2 { r8 c''8 c''8 } c''4",
    "\\tuplet 3/2 { c''8 c''8 c''8 c''8 c''8 c''8 } \\tuplet 6/4 { c''16 c''16 c''16 c''16 c''16 c''16 } c''4",
    "\\tuplet 3/2 { g'4 c''4 r4 } c''2",
];

fn sign_text(a: Option<PrintedAccidental>) -> Option<String> {
    let a = a?;
    let s = match a.sign {
        Sign::DoubleFlat => "bb",
        Sign::Flat => "b",
        Sign::Natural => "n",
        Sign::Sharp => "#",
        Sign::DoubleSharp => "x",
        Sign::NaturalFlat => "nb",
        Sign::NaturalSharp => "n#",
    };
    Some(if a.cautionary { format!("({s})") } else { s.to_string() })
}

fn dump_piece(file: &str, ts: &str, key: (i8, &str), bars: &[&str]) {
    let n = notate(&single(ts, Clef::Treble, key.0, bars));
    for (m, text) in bars.iter().enumerate() {
        let v = voice0(&n, m);
        let accs: Vec<Vec<String>> = v
            .events
            .iter()
            .map(|e| match &e.item {
                Item::Chord(hs) => hs.iter().filter_map(|h| sign_text(h.accidental)).collect(),
                _ => Vec::new(),
            })
            .collect();
        let tuplets: Vec<(bool, &str)> = v
            .tuplets
            .iter()
            .map(|t| (t.bracket, if t.side == Dir::Up { "up" } else { "down" }))
            .collect();
        let line = serde_json::json!({
            "file": file, "time": ts, "key": key.1, "bar": text,
            "beams": v.beams.iter().map(|g| g.events.clone()).collect::<Vec<_>>(),
            "stems": stems(&n, m, 0), "accs": accs, "tuplets": tuplets,
        });
        println!("CASE {line}");
    }
}

/// Dumps the decisions for the LilyPond comparison (`cargo test --test notation -- --ignored
/// --nocapture dump_for_lilypond`): one JSON line per bar.
#[test]
#[ignore = "development aid: prints the notation decisions, one JSON line per bar"]
fn dump_for_lilypond() {
    for (ts, text, _) in BEAM_CASES {
        dump_piece(&format!("beams {ts}"), ts, (0, "\\key c \\major"), &[text]);
    }
    dump_piece("stems", "4/4", (0, "\\key c \\major"), STEM_CASES);
    dump_piece("accidentals", "4/4", (1, "\\key g \\major"), ACC_CASES);
    dump_piece("tuplets", "4/4", (0, "\\key c \\major"), TUPLET_CASES);
}
