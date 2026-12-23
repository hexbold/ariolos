//! Combining player pairs (a display option, never forced): two players' staves shown as one,
//! as in a condensed score. A pure pass from [`Piece`] to [`Piece`] between [`crate::front`] and
//! [`crate::notation`]; the source, MusicXML, MIDI and playback keep one stream per player.
//!
//! Pairs ([`Spec`]): named by stream (bar-variable prefix), or found by name when [`Spec::auto`] is set: adjacent
//! staves `<base> <n>` with consecutive numbers, the first odd (1 and 2, 3 and 4, I and II), whose
//! base holds one of the wind words ([`WORDS`]) as a whole singular word. So "Violin I" and "Violin
//! II", "Violinen I" and "Violinen II", or a lone "Trumpet 3" never pair. Explicit pairs take their
//! staves first; a refused explicit pair keeps its two staves from being paired again by name,
//! though each may still pair with its other neighbour. [`Spec::skip`] leaves found pairs alone. A
//! pair that cannot be combined stays on two staves with one warning (`combine.stream`,
//! `.adjacent`, `.group`, `.kind`, `.voices`, `.polyphony`, `.lyrics`, `.clef`), however often it is
//! listed; [`apply`] never fails.
//!
//! Per pair, each measure is cut into cells where both players have an event boundary, never
//! inside an event, a tuplet or a beam group of either player. A cell is a rest (no chord), a
//! solo (one player has chords), unison (both players' events equal: onsets, durations, written
//! values, heads with their accidental requests and ties, grace notes, tuplets, marks) or apart.
//! Rests, solos and unison print one voice; apart prints two, player 1 with stems up (`sub` 1),
//! player 2 with stems down (`sub` 2). Until nothing changes, cells become apart when
//! - a unison or solo run shorter than a half note lies between sounding runs (no label chatter);
//! - a tie would join a printed note to a hidden one or to the other voice (ties pair by voice
//!   and `sub`), or a unison would hide that one player holds a note into it the other attacks
//!   (the players' ties into a unison must be alike);
//! - a hidden event carries a mark no equal printed twin shows (pedal marks always), except a
//!   `\!`, which stays on the spacer so a hairpin opened earlier still closes;
//! - a slur would lose its start or its end, or a dynamic spanner (hairpin, `\cresc`) its start;
//! - a unison lies under a slur, crescendo or diminuendo of one player only (the other has none
//!   of that sort open over it), which would read as both players'.
//!
//! A hidden event becomes a spacer and keeps its source address ([`Event::src`]); the hidden
//! unison twin's tuplets go. Of its marks only a `\!` stays, and a hidden event that ends a printed
//! dynamic spanner (with a dynamic, `\!` or the next spanner, which its printed twin shows) gets
//! one, so the spanner still closes there; the layout ends it where the twin's would end. The first main note of a run gets its label ([`PartLabel`]): "a2" for
//! unison, "1." or "2." for a solo, again after a change of state or a whole measure of rest.
//! The second player's staff is merged into the first one's ([`crate::ir::Staff::merged_into`]) and its
//! voice moves there; staves keep their numbers. The shown staff takes the combined names
//! ("Flutes 1.2", "Fl. 1.2").

use ariolos_score::frac::Frac;

use crate::ir::{Event, EventKind, GraceGroup, GroupKind, Mark, PartLabel, Piece, Side, Sound, StaffKind, TextSpanKind, TupletSpan, VoiceMeasure};
use crate::notation::{self, BeamGroup, Notated};
use crate::Error;

/// What to combine. [`Spec::default`] combines nothing; the display setting `{"combine": {}}`
/// is `auto: true` with no explicit pairs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Spec {
    /// Find pairs by instrument name.
    pub auto: bool,
    /// Pairs by stream (the first is player 1), before the found ones.
    pub pairs: Vec<PairSpec>,
    /// Found pairs to leave alone, by stream in either order.
    pub skip: Vec<[String; 2]>,
}

/// Two players by stream ([`crate::ir::Voice::stream`], the bar-variable prefix: `btb` for bars
/// `btb.1`, whatever the assembly is called), with the shown staff's names; absent names join
/// the players' own ("Bass Trombone, Tuba"), a blank one is none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairSpec {
    pub streams: [String; 2],
    pub name: Option<String>,
    pub short: Option<String>,
}

/// The combined piece, the pairs left on two staves (warnings) and the pairs applied, from the
/// top staff down.
#[derive(Debug, Clone, PartialEq)]
pub struct Combined {
    pub piece: Piece,
    pub warnings: Vec<Error>,
    pub pairs: Vec<Applied>,
}

/// One combined pair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Applied {
    /// Player 1's and player 2's stream.
    pub streams: [String; 2],
    /// Player 1's staff (shown) and player 2's (merged into it).
    pub staves: [usize; 2],
    /// The shown staff's names as drawn: trimmed, `None` when there is none.
    pub name: Option<String>,
    pub short: Option<String>,
    /// Found by name rather than listed in [`Spec::pairs`].
    pub auto: bool,
    /// Time per state over the piece, in whole notes.
    pub time: Shares,
}

/// How long a pair rests, plays one voice (solo or unison) and two voices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shares {
    pub rest: Frac,
    pub solo: Frac,
    pub unison: Frac,
    pub apart: Frac,
}

/// The instrument words of automatic pairs, singular and plural.
pub const WORDS: [(&str, &str); 9] = [
    ("Flute", "Flutes"),
    ("Oboe", "Oboes"),
    ("Clarinet", "Clarinets"),
    ("Bassoon", "Bassoons"),
    ("Saxophone", "Saxophones"),
    ("Horn", "Horns"),
    ("Trumpet", "Trumpets"),
    ("Cornet", "Cornets"),
    ("Trombone", "Trombones"),
];

/// Combines the pairs of `spec` (see the module documentation). Never fails: a pair that
/// cannot be combined stays as it is, with a warning.
pub fn apply(piece: &Piece, spec: &Spec) -> Combined {
    let mut warnings = Vec::new();
    let found = find_pairs(piece, spec, &mut warnings);
    let mut out = piece.clone();
    let mut pairs = Vec::new();
    if !found.is_empty() {
        let notated = notation::notate(piece);
        for pair in &found {
            pairs.push(combine_pair(piece, &notated, pair, &mut out));
        }
    }
    pairs.sort_by_key(|a: &Applied| a.staves[0].min(a.staves[1]));
    Combined { piece: out, warnings, pairs }
}

// ------------------------------------------------------------------------------------------
// Pairs and their eligibility
// ------------------------------------------------------------------------------------------

/// A pair that passed every check.
#[derive(Debug, Clone)]
struct Found {
    voices: [usize; 2],
    staves: [usize; 2],
    name: Option<String>,
    short: Option<String>,
    auto: bool,
}

fn find_pairs(piece: &Piece, spec: &Spec, warnings: &mut Vec<Error>) -> Vec<Found> {
    let mut used = vec![false; piece.staves.len()];
    // Staves an earlier pass combined take part in nothing (so a second pass changes nothing).
    for (s, st) in piece.staves.iter().enumerate() {
        if let Some(t) = st.merged_into {
            used[s] = true;
            if let Some(u) = used.get_mut(t) {
                *u = true;
            }
        }
    }
    let mut out: Vec<Found> = Vec::new();
    // One warning per pair left on two staves: a pair listed twice is combined or refused once,
    // and the found pair on the staves of a refused explicit one is not looked at again (the
    // explicit pair takes its staves first, and its warning stands for them).
    let mut refused: Vec<[usize; 2]> = Vec::new();
    let mut unknown: Vec<[&str; 2]> = Vec::new();
    for pair in &spec.pairs {
        let [a, b] = &pair.streams;
        let at = format!("{a}+{b}");
        let voice = |s: &str| piece.voices.iter().position(|v| v.stream == s);
        let (Some(va), Some(vb)) = (voice(a), voice(b)) else {
            let streams = sorted([a.as_str(), b.as_str()]);
            if !unknown.contains(&streams) {
                unknown.push(streams);
                let missing = if voice(a).is_none() { a } else { b };
                warnings.push(refusal("combine.stream", a, b, &format!("there is no stream {missing}")).at(missing.as_str()));
            }
            continue;
        };
        let staves = [piece.voices[va].staff, piece.voices[vb].staff];
        // Combined by an earlier pass: nothing to do.
        if staves[0] == staves[1] && piece.staves.iter().any(|st| st.merged_into == Some(staves[0])) {
            continue;
        }
        let key = sorted(staves);
        if out.iter().any(|f| sorted(f.staves) == key) || refused.contains(&key) {
            continue;
        }
        let why = if staves.iter().any(|&s| used.get(s).copied().unwrap_or(true)) {
            Err(refusal("combine.stream", a, b, "a stream is already combined with another"))
        } else if staves[0].abs_diff(staves[1]) != 1 {
            Err(refusal("combine.adjacent", a, b, "they are not on neighbouring staves"))
        } else {
            eligible(piece, staves, Some([va, vb]))
        };
        if let Err(e) = why {
            refused.push(key);
            warnings.push(e.at(at));
            continue;
        }
        let names = |s: usize| (shown_name(piece.staves[s].name.as_deref()), shown_name(piece.staves[s].short_name.as_deref()));
        let ((na, sa), (nb, sb)) = (names(staves[0]), names(staves[1]));
        // A name given blank is no name.
        let name = pair.name.as_deref().map_or_else(|| join_any(na, nb), |n| shown_name(Some(n)));
        let short = pair.short.as_deref().map_or_else(|| join_any(sa, sb), |n| shown_name(Some(n)));
        used[staves[0]] = true;
        used[staves[1]] = true;
        out.push(Found { voices: [va, vb], staves, name, short, auto: false });
    }
    if spec.auto {
        let mut s = 0;
        while s + 1 < piece.staves.len() {
            if used[s] || used[s + 1] {
                s += 1;
                continue;
            }
            let (Some(name_a), Some(name_b)) = (&piece.staves[s].name, &piece.staves[s + 1].name) else {
                s += 1;
                continue;
            };
            let Some(name) = auto_name(name_a, name_b) else {
                s += 1;
                continue;
            };
            let streams = |st: usize| -> Vec<&str> {
                piece.voices.iter().filter(|v| v.staff == st && !v.pedal).map(|v| v.stream.as_str()).collect()
            };
            let (ia, ib) = (streams(s), streams(s + 1));
            let skipped = spec.skip.iter().any(|[x, y]| {
                ia.iter().any(|a| ib.iter().any(|b| (x == a && y == b) || (x == b && y == a)))
            });
            if !skipped && !refused.contains(&[s, s + 1]) {
                let label = |v: &[&str], st: usize| v.first().map_or_else(|| format!("staff {st}"), |x| x.to_string());
                let (la, lb) = (label(&ia, s), label(&ib, s + 1));
                match eligible(piece, [s, s + 1], None) {
                    Ok(voices) => {
                        let short = match (shown_name(piece.staves[s].short_name.as_deref()), shown_name(piece.staves[s + 1].short_name.as_deref())) {
                            (Some(x), Some(y)) => Some(join_short(&x, &y)),
                            _ => None,
                        };
                        used[s] = true;
                        used[s + 1] = true;
                        out.push(Found { voices, staves: [s, s + 1], name: Some(name), short, auto: true });
                    }
                    Err(e) => warnings.push(e.at(format!("{la}+{lb}"))),
                }
            }
            s += 2;
        }
    }
    out
}

fn sorted<T: Ord>(mut pair: [T; 2]) -> [T; 2] {
    pair.sort();
    pair
}

fn refusal(code: &'static str, a: &str, b: &str, why: &str) -> Error {
    Error::new(code, format!("{a} and {b} stay on two staves: {why}"))
}

/// The checks after adjacency, in order; the players' voices when they pass. `voices` are
/// the named streams of an explicit pair; a found pair takes the staves' own voices.
fn eligible(piece: &Piece, staves: [usize; 2], voices: Option<[usize; 2]>) -> Result<[usize; 2], Error> {
    let stream = |s: usize| {
        piece.voices.iter().find(|v| v.staff == s && !v.pedal).map_or_else(|| format!("staff {s}"), |v| v.stream.clone())
    };
    let (a, b) = match voices {
        Some([va, vb]) => (piece.voices[va].stream.clone(), piece.voices[vb].stream.clone()),
        None => (stream(staves[0]), stream(staves[1])),
    };
    let no = |code: &'static str, why: &str| refusal(code, &a, &b, why);
    let (lo, hi) = (staves[0].min(staves[1]), staves[0].max(staves[1]));
    for g in &piece.groups {
        let holds = |s: usize| g.first <= s && s <= g.last;
        if holds(lo) != holds(hi) {
            return Err(no("combine.group", "a bracket or brace begins or ends between them"));
        }
        if g.kind == GroupKind::Brace && holds(lo) {
            return Err(no("combine.group", "they are on a grand staff"));
        }
        if g.first == lo && g.last == hi {
            return Err(no("combine.group", "they form a group of their own, whose name would print twice"));
        }
    }
    let (sa, sb) = (&piece.staves[staves[0]], &piece.staves[staves[1]]);
    if sa.kind != StaffKind::Pitched || sb.kind != StaffKind::Pitched || sa.lines != sb.lines {
        return Err(no("combine.kind", "only two pitched staves with equal lines combine"));
    }
    let mut found = [0usize; 2];
    for p in 0..2 {
        // A pedal voice counts too: the two players' pedal lines would stack under one staff,
        // nothing telling whose each is.
        let on: Vec<usize> = (0..piece.voices.len()).filter(|&v| piece.voices[v].staff == staves[p]).collect();
        let ok = on.len() == 1
            && !piece.voices[on[0]].pedal
            && piece.voices[on[0]].role.is_none()
            && voices.is_none_or(|vs| vs[p] == on[0]);
        if !ok {
            return Err(no("combine.voices", "each staff needs exactly one voice, without \\voiceOne to \\voiceFour or a pedal voice"));
        }
        found[p] = on[0];
    }
    for m in &piece.measures {
        for vm in m.voices.iter().filter(|vm| found.contains(&vm.voice)) {
            if vm.events.iter().any(|e| e.sub > 0) {
                let why = format!("{}.{} has two voices (<< \\\\ >>)", piece.voices[vm.voice].stream, m.label);
                return Err(no("combine.polyphony", &why));
            }
        }
    }
    if piece.lyrics.iter().any(|l| found.contains(&l.voice) || staves.contains(&l.staff)) {
        return Err(no("combine.lyrics", "a player sings lyrics"));
    }
    for m in &piece.measures {
        let (Some(x), Some(y)) = (m.staves.get(staves[0]), m.staves.get(staves[1])) else { continue };
        let changes = |s: usize| m.clef_changes.iter().filter(|c| c.staff == s).map(|c| (c.onset, c.grace_before, c.clef)).collect::<Vec<_>>();
        let octaves = |s: usize| m.ottava_changes.iter().filter(|c| c.staff == s).map(|c| (c.onset, c.grace_before, c.level)).collect::<Vec<_>>();
        if x.clef != y.clef || x.key != y.key || x.ottava != y.ottava || x.ottava_change != y.ottava_change
            || changes(staves[0]) != changes(staves[1]) || octaves(staves[0]) != octaves(staves[1]) {
            let why = format!("their clef, key or ottava differs from bar {} on", m.label);
            return Err(no("combine.clef", &why));
        }
    }
    Ok(found)
}

/// A staff name `<base> <n>`: the base, the numeral as written and its value.
fn numbered(name: &str) -> Option<(&str, &str, u32)> {
    let (base, num) = name.trim().rsplit_once(' ')?;
    let base = base.trim_end();
    if base.is_empty() {
        return None;
    }
    let n = if !num.is_empty() && num.bytes().all(|b| b.is_ascii_digit()) { num.parse().ok()? } else { roman(num)? };
    (n > 0).then_some((base, num, n))
}

/// The value of a roman numeral in its usual form (I to XXXIX); `None` otherwise.
fn roman(s: &str) -> Option<u32> {
    const UNITS: [&str; 10] = ["", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX"];
    let tens = s.bytes().take_while(|&b| b == b'X').count();
    let rest = &s[tens..];
    if tens > 3 || (rest.is_empty() && tens == 0) {
        return None;
    }
    let units = UNITS.iter().position(|u| *u == rest)?;
    Some(tens as u32 * 10 + units as u32)
}

/// The plural base of a base that holds one of [`WORDS`] as a whole word ("Horn in F" gives
/// "Horns in F").
fn plural_base(base: &str) -> Option<String> {
    let mut start = None;
    for (i, c) in base.char_indices().chain(std::iter::once((base.len(), ' '))) {
        if c.is_alphanumeric() {
            start.get_or_insert(i);
            continue;
        }
        let Some(s) = start.take() else { continue };
        let word = &base[s..i];
        if WORDS.iter().any(|(w, _)| w.eq_ignore_ascii_case(word)) {
            let s_suffix = if word.chars().all(|c| c.is_uppercase()) { "S" } else { "s" };
            return Some(format!("{}{s_suffix}{}", &base[..i], &base[i..]));
        }
    }
    None
}

/// The combined name of two staff names that form an automatic pair ("Flute 1" and "Flute 2"
/// give "Flutes 1.2"); `None` when they do not pair.
fn auto_name(a: &str, b: &str) -> Option<String> {
    let (base_a, num_a, n) = numbered(a)?;
    let (base_b, num_b, m) = numbered(b)?;
    let style = |s: &str| s.bytes().all(|c| c.is_ascii_digit());
    if base_a != base_b || n % 2 == 0 || m != n + 1 || style(num_a) != style(num_b) {
        return None;
    }
    Some(format!("{} {num_a}.{num_b}", plural_base(base_a)?))
}

/// Short names with equal bases join their numbers ("Fl. 1.2"), others are listed ("Ob., Eh.").
fn join_short(a: &str, b: &str) -> String {
    match (numbered(a), numbered(b)) {
        (Some((ba, na, _)), Some((bb, nb, _))) if ba == bb => format!("{ba} {na}.{nb}"),
        _ => format!("{a}, {b}"),
    }
}

/// A name as the staff draws it ([`crate::layout::labels`]): trimmed, `None` when blank.
fn shown_name(name: Option<&str>) -> Option<String> {
    name.map(str::trim).filter(|t| !t.is_empty()).map(str::to_string)
}

fn join_any(a: Option<String>, b: Option<String>) -> Option<String> {
    match (a, b) {
        (Some(a), Some(b)) => Some(format!("{a}, {b}")),
        (a, b) => a.or(b),
    }
}

// ------------------------------------------------------------------------------------------
// Cells
// ------------------------------------------------------------------------------------------

fn add(a: Frac, b: Frac) -> Frac {
    a.checked_add(b).unwrap_or(a)
}

fn sub(a: Frac, b: Frac) -> Frac {
    b.checked_mul(Frac::int(-1)).and_then(|nb| a.checked_add(nb)).unwrap_or(Frac::ZERO)
}

fn end_of(e: &Event) -> Frac {
    add(e.onset, e.dur)
}

fn half() -> Frac {
    Frac::new(1, 2).unwrap_or(Frac::ZERO)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Rest,
    Solo1,
    Solo2,
    Unison,
    Apart,
}

/// How a player's events in a cell come out: printed with this `sub`, or hidden (spacers).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Emit {
    Kept(u8),
    Gone,
}

#[derive(Debug, Clone)]
struct Cell {
    measure: usize,
    t0: Frac,
    t1: Frac,
    /// Per player, its events in the cell (indices into the measure voice's events), in order.
    events: [Vec<usize>; 2],
    state: State,
    /// The players' events are equal (unison, or equal rests): the hidden player's twin prints.
    equal: bool,
    /// In a rest cell, the player whose rests print.
    keeper: usize,
}

impl Cell {
    fn emit(&self, p: usize) -> Emit {
        let printed = match self.state {
            State::Apart => return Emit::Kept(p as u8 + 1),
            State::Unison | State::Solo1 => 0,
            State::Solo2 => 1,
            State::Rest => self.keeper,
        };
        if p == printed {
            Emit::Kept(0)
        } else {
            Emit::Gone
        }
    }

    fn len(&self) -> Frac {
        sub(self.t1, self.t0)
    }
}

/// The two players' bars and notation in one measure.
struct Bars<'a> {
    events: [&'a [Event]; 2],
    tuplets: [&'a [TupletSpan]; 2],
    grace_groups: [&'a [GraceGroup]; 2],
    beams: [&'a [BeamGroup]; 2],
}

/// Cut points of a measure: where both players have an event boundary, outside every
/// event, tuplet and beam group of either player.
fn cut_points(length: Frac, bars: &Bars) -> Vec<Frac> {
    let mut cand = vec![Frac::ZERO, length];
    let mut spans: Vec<(Frac, Frac)> = Vec::new();
    for p in 0..2 {
        let evs = bars.events[p];
        for e in evs.iter().filter(|e| e.grace.is_none()) {
            cand.push(e.onset);
            cand.push(end_of(e));
            spans.push((e.onset, end_of(e)));
        }
        for t in bars.tuplets[p] {
            let inside = evs.get(t.first..=t.last.min(evs.len().saturating_sub(1))).unwrap_or(&[]);
            if let (Some(a), Some(b)) = (inside.iter().map(|e| e.onset).min(), inside.iter().map(end_of).max()) {
                spans.push((a, b));
            }
        }
        for g in bars.beams[p].iter().filter(|g| !g.grace) {
            if let (Some(a), Some(b)) = (g.events.first().and_then(|&i| evs.get(i)), g.events.last().and_then(|&i| evs.get(i))) {
                spans.push((a.onset, end_of(b)));
            }
        }
    }
    cand.retain(|&t| Frac::ZERO <= t && t <= length && !spans.iter().any(|&(a, b)| a < t && t < b));
    cand.sort();
    cand.dedup();
    cand
}

/// Equal for unison: timing, heads, branch, grace, marks and written beaming.
fn same_event(x: &Event, y: &Event) -> bool {
    x.onset == y.onset
        && x.dur == y.dur
        && x.written == y.written
        && x.kind == y.kind
        && x.rest_at == y.rest_at
        && x.sub == y.sub
        && x.grace == y.grace
        && x.marks == y.marks
        && x.beam == y.beam
        && x.beam_holds == y.beam_holds
}

/// The tuplets starting among `idx`, relative to the first of them.
fn tuplets_in(tuplets: &[TupletSpan], idx: &[usize]) -> Vec<(usize, usize, u32, u32)> {
    let Some(&base) = idx.first() else { return Vec::new() };
    let mut out: Vec<_> = tuplets
        .iter()
        .filter(|t| idx.contains(&t.first))
        .map(|t| (t.first - base, t.last.saturating_sub(base), t.actual, t.normal))
        .collect();
    out.sort_unstable();
    out
}

/// Grace-command boundaries affect implicit slurs even when all note events match.
fn graces_in(groups: &[GraceGroup], idx: &[usize]) -> Vec<(usize, usize)> {
    let Some(&base) = idx.first() else { return Vec::new() };
    groups.iter().filter(|g| idx.contains(&g.first)).map(|g| (g.first - base, g.last.saturating_sub(base))).collect()
}

fn measure_cells(k: usize, length: Frac, bars: &Bars) -> Vec<Cell> {
    let cuts = cut_points(length, bars);
    let mut cells: Vec<Cell> = cuts
        .windows(2)
        .map(|w| Cell {
            measure: k,
            t0: w[0],
            t1: w[1],
            events: [Vec::new(), Vec::new()],
            state: State::Rest,
            equal: false,
            keeper: 0,
        })
        .collect();
    if cells.is_empty() {
        cells.push(Cell {
            measure: k,
            t0: Frac::ZERO,
            t1: length,
            events: [Vec::new(), Vec::new()],
            state: State::Rest,
            equal: false,
            keeper: 0,
        });
    }
    for p in 0..2 {
        for (i, e) in bars.events[p].iter().enumerate() {
            let c = cells.iter().rposition(|c| c.t0 <= e.onset).unwrap_or(0);
            cells[c].events[p].push(i);
        }
    }
    for c in &mut cells {
        let chord = |p: usize| c.events[p].iter().any(|&i| matches!(bars.events[p][i].kind, EventKind::Chord(_)));
        let [a, b] = [&c.events[0], &c.events[1]];
        c.equal = a.len() == b.len()
            && a.iter().zip(b).all(|(&i, &j)| same_event(&bars.events[0][i], &bars.events[1][j]))
            && tuplets_in(bars.tuplets[0], a) == tuplets_in(bars.tuplets[1], b)
            && graces_in(bars.grace_groups[0], a) == graces_in(bars.grace_groups[1], b);
        c.state = match (chord(0), chord(1)) {
            _ if !c.equal && c.events.iter().enumerate().any(|(p, es)| es.iter().any(|&i| bars.events[p][i].rest_at.is_some())) => State::Apart,
            (false, false) => State::Rest,
            (true, false) => State::Solo1,
            (false, true) => State::Solo2,
            (true, true) if c.equal => State::Unison,
            (true, true) => State::Apart,
        };
        if c.state == State::Rest && !c.equal {
            // The player with fewer rests, so a whole-bar rest stays one centred rest.
            let rests = |p: usize| {
                c.events[p].iter().filter(|&&i| matches!(bars.events[p][i].kind, EventKind::Rest | EventKind::MeasureRest)).count()
            };
            let (r0, r1) = (rests(0), rests(1));
            c.keeper = usize::from(r1 > 0 && (r0 == 0 || r1 < r0));
        }
    }
    cells
}

// ------------------------------------------------------------------------------------------
// The rules that turn one voice into two
// ------------------------------------------------------------------------------------------

/// An event of the pair: player, measure, event index (in the player's bar), and its cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct At {
    p: usize,
    measure: usize,
    event: usize,
    cell: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SpanKind {
    Trill,
    Glissando,
    Slur,
    Phrasing,
    /// A hairpin or a spelled-out crescendo, ended by the next dynamic mark of the voice.
    Dynamic,
}

#[derive(Debug, Clone, Copy)]
struct Span {
    kind: SpanKind,
    side: Side,
    start: At,
    end: Option<At>,
}

/// Maximal runs of cells with one state, as index ranges.
fn runs(cells: &[Cell]) -> Vec<std::ops::Range<usize>> {
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    for (i, c) in cells.iter().enumerate() {
        match out.last_mut() {
            Some(r) if cells[r.start].state == c.state => r.end = i + 1,
            _ => out.push(i..i + 1),
        }
    }
    out
}

fn set_apart(cells: &mut [Cell], i: usize) -> bool {
    if cells[i].state == State::Apart {
        return false;
    }
    cells[i].state = State::Apart;
    true
}

/// A unison or solo run shorter than a half note between sounding runs becomes two voices.
fn short_runs(cells: &mut [Cell]) -> bool {
    let rs = runs(cells);
    let mut changed = false;
    for w in 1..rs.len().saturating_sub(1) {
        let state = cells[rs[w].start].state;
        if !matches!(state, State::Unison | State::Solo1 | State::Solo2) {
            continue;
        }
        let sounding = |r: &std::ops::Range<usize>| cells[r.start].state != State::Rest;
        let len = rs[w].clone().fold(Frac::ZERO, |t, i| add(t, cells[i].len()));
        if len < half() && sounding(&rs[w - 1]) && sounding(&rs[w + 1]) {
            for i in rs[w].clone() {
                changed |= set_apart(cells, i);
            }
        }
    }
    changed
}

/// A tie joins two events of one player that must come out alike: both printed with the same
/// `sub`, or both hidden behind their twins.
fn tie_closure(cells: &mut [Cell], links: &[(usize, usize, usize)]) -> bool {
    let mut changed = false;
    for &(p, x, y) in links {
        if x != y && cells[x].emit(p) != cells[y].emit(p) {
            changed |= set_apart(cells, x);
            changed |= set_apart(cells, y);
        }
    }
    changed
}

/// A unison needs each player's ties into it alike: a note one player holds into it while the
/// other attacks it would print as a tied continuation, hiding the attack. `tied_in` holds per cell
/// and player the sounds tied into the cell from an earlier one.
fn tie_into_unison(cells: &mut [Cell], tied_in: &[[Vec<Sound>; 2]]) -> bool {
    let mut changed = false;
    for (i, t) in tied_in.iter().enumerate() {
        if cells[i].state == State::Unison && t[0] != t[1] {
            changed |= set_apart(cells, i);
        }
    }
    changed
}

/// A hidden event's marks must be shown by its printed twin; a pedal mark is never hidden.
fn mark_rule(cells: &mut [Cell], piece: &Piece, slots: &[[Option<usize>; 2]]) -> bool {
    let mut changed = false;
    for i in 0..cells.len() {
        let c = &cells[i];
        let mut apart = false;
        for p in 0..2 {
            if c.emit(p) != Emit::Gone {
                continue;
            }
            let evs = events_of(piece, slots, c.measure, p);
            for &e in &c.events[p] {
                let marks = &evs[e].marks;
                let pedal = marks.iter().any(|m| matches!(m, Mark::SustainOn | Mark::SustainOff));
                let unshown = !c.equal && marks.iter().any(|m| !matches!(m, Mark::HairpinEnd | Mark::TrillEnd));
                apart |= pedal || unshown;
            }
        }
        if apart {
            changed |= set_apart(cells, i);
        }
    }
    changed
}

/// The end time of a spanner, for comparing a hidden twin's spanner with the printed one's.
fn end_time(piece: &Piece, slots: &[[Option<usize>; 2]], end: Option<At>) -> Option<(usize, Frac)> {
    end.map(|a| (a.measure, events_of(piece, slots, a.measure, a.p)[a.event].onset))
}

/// A slur or dynamic spanner keeps its start and end: a printed slur start needs a printed end; a
/// printed dynamic spanner may end on a hidden event, whose spacer keeps a `\!` for it
/// ([`closing`]); a hidden start needs the twin's spanner to end at the same time.
fn span_closure(cells: &mut [Cell], spans: &[Span], piece: &Piece, slots: &[[Option<usize>; 2]]) -> bool {
    let mut changed = false;
    for s in spans {
        let p = s.start.p;
        match cells[s.start.cell].emit(p) {
            Emit::Kept(_) => {
                let Some(end) = s.end else { continue };
                if cells[end.cell].emit(p) != Emit::Gone {
                    continue;
                }
                if !matches!(s.kind, SpanKind::Dynamic | SpanKind::Trill) {
                    changed |= set_apart(cells, end.cell);
                }
            }
            Emit::Gone => {
                // The twin: the other player's event at the same place in an equal cell.
                let c = &cells[s.start.cell];
                let place = c.events[p].iter().position(|&e| e == s.start.event);
                let twin = place.and_then(|i| c.events[1 - p].get(i)).filter(|_| c.equal);
                let shown = twin.and_then(|&te| {
                    let q = 1 - p;
                    spans.iter().find(|o| o.kind == s.kind && o.side == s.side && o.start.p == q && o.start.measure == s.start.measure && o.start.event == te)
                });
                let same = shown.is_some_and(|o| end_time(piece, slots, o.end) == end_time(piece, slots, s.end));
                if !same {
                    changed |= set_apart(cells, s.start.cell);
                }
            }
        }
    }
    changed
}

/// A unison under a slur, crescendo or diminuendo (hairpin or spelled out) of one player only
/// becomes two voices: one voice marked "a2" under it would read as both players'. The unison
/// stays where both have the same sorts open over it: there the one voice's spanner is both
/// players' (an equal pair is drawn once). Over a cell: a spanner's cells after its start up
/// to its end, the end's own cell too when an earlier event of the player stands in it; to the
/// piece's end for a dynamic spanner never ended. A slur never closed is not drawn.
fn spanned_unison(cells: &mut [Cell], spans: &[Span], piece: &Piece, slots: &[[Option<usize>; 2]]) -> bool {
    // Per cell/player: ordinary and phrasing slurs with their sides, crescendo, diminuendo.
    let mut over: Vec<[Vec<u8>; 2]> = vec![[Vec::new(), Vec::new()]; cells.len()];
    for s in spans {
        let p = s.start.p;
        let sort = match s.kind {
            SpanKind::Glissando => 11,
            SpanKind::Trill => 8 + match s.side { Side::Auto => 0, Side::Above => 1, Side::Below => 2 },
            SpanKind::Slur | SpanKind::Phrasing if s.end.is_none() => continue,
            SpanKind::Slur | SpanKind::Phrasing => {
                let base = if s.kind == SpanKind::Phrasing { 3 } else { 0 };
                base + match s.side { Side::Auto => 0, Side::Above => 1, Side::Below => 2 }
            },
            SpanKind::Dynamic => {
                let marks = &events_of(piece, slots, s.start.measure, p)[s.start.event].marks;
                let up = marks.iter().rev().find_map(|m| match m {
                    Mark::HairpinStart { crescendo } => Some(*crescendo),
                    Mark::TextSpan { kind } => Some(*kind == TextSpanKind::Cresc),
                    _ => None,
                });
                if up.unwrap_or(true) {
                    6
                } else {
                    7
                }
            }
        };
        let last = match s.end {
            Some(e) if cells[e.cell].events[e.p].first() == Some(&e.event) => e.cell,
            Some(e) => e.cell + 1,
            None => cells.len(),
        };
        for o in over.iter_mut().take(last).skip(s.start.cell + 1) {
            if !o[p].contains(&sort) {
                o[p].push(sort);
            }
        }
    }
    let mut changed = false;
    for (i, o) in over.iter_mut().enumerate() {
        o[0].sort_unstable();
        o[1].sort_unstable();
        if cells[i].state == State::Unison && o[0] != o[1] {
            changed |= set_apart(cells, i);
        }
    }
    changed
}

/// The hidden events that end a printed dynamic spanner, as (measure, player, event): their
/// spacers keep a `\!` so the spanner closes there. The end event carries a dynamic, a `\!` or
/// the next spanner's start (the next dynamic mark of the voice), and the mark rule left it hidden
/// only behind an equal printed twin or with a `\!` alone.
fn closing(cells: &[Cell], spans: &[Span]) -> Vec<(usize, usize, usize)> {
    spans
        .iter()
        .filter(|s| s.kind == SpanKind::Dynamic && cells[s.start.cell].emit(s.start.p) != Emit::Gone)
        .filter_map(|s| s.end)
        .filter(|e| cells[e.cell].emit(e.p) == Emit::Gone)
        .map(|e| (e.measure, e.p, e.event))
        .collect()
}

/// Player `p`'s events in measure `k` (none when it has no bar there).
fn events_of<'a>(piece: &'a Piece, slots: &[[Option<usize>; 2]], k: usize, p: usize) -> &'a [Event] {
    slots[k][p].map_or(&[][..], |s| piece.measures[k].voices[s].events.as_slice())
}

fn spanner_mark(m: &Mark) -> bool {
    matches!(m, Mark::Dynamic(_) | Mark::HairpinStart { .. } | Mark::HairpinEnd | Mark::TextSpan { .. })
}

// ------------------------------------------------------------------------------------------
// One pair
// ------------------------------------------------------------------------------------------

/// One pair's cells, with what the rules read: the players' bar slots per measure, the tie links
/// (player, cell, cell), the ties into each cell and the spanners.
struct Raw {
    slots: Vec<[Option<usize>; 2]>,
    cells: Vec<Cell>,
    links: Vec<(usize, usize, usize)>,
    /// Per cell and player: the sounds tied into the cell from an earlier one, sorted.
    tied_in: Vec<[Vec<Sound>; 2]>,
    spans: Vec<Span>,
}

fn raw(src: &Piece, notated: &Notated, voices: [usize; 2]) -> Raw {
    let slot_of = |k: usize, v: usize| src.measures[k].voices.iter().position(|vm| vm.voice == v);
    let slots: Vec<[Option<usize>; 2]> =
        (0..src.measures.len()).map(|k| [slot_of(k, voices[0]), slot_of(k, voices[1])]).collect();

    // Cells, and each event's cell.
    let mut cells: Vec<Cell> = Vec::new();
    let mut cell_of: Vec<[Vec<usize>; 2]> = Vec::with_capacity(src.measures.len());
    for (k, m) in src.measures.iter().enumerate() {
        let bar = |p: usize| -> (&[Event], &[TupletSpan], &[GraceGroup], &[BeamGroup]) {
            match slots[k][p] {
                Some(s) => {
                    let vm: &VoiceMeasure = &m.voices[s];
                    let beams = notated.measures.get(k).and_then(|n| n.voices.get(s)).map_or(&[][..], |v| v.beams.as_slice());
                    (&vm.events, &vm.tuplets, &vm.grace_groups, beams)
                }
                None => (&[], &[], &[], &[]),
            }
        };
        let ((e0, t0, g0, b0), (e1, t1, g1, b1)) = (bar(0), bar(1));
        let bars = Bars { events: [e0, e1], tuplets: [t0, t1], grace_groups: [g0, g1], beams: [b0, b1] };
        let base = cells.len();
        let here = measure_cells(k, m.length, &bars);
        let mut of = [vec![0; e0.len()], vec![0; e1.len()]];
        for (ci, c) in here.iter().enumerate() {
            for (of_p, events) in of.iter_mut().zip(&c.events) {
                for &e in events {
                    of_p[e] = base + ci;
                }
            }
        }
        cell_of.push(of);
        cells.extend(here);
    }

    // Each player's events in time order: all of them, and the main ones.
    let at = |p: usize, k: usize, e: usize| At { p, measure: k, event: e, cell: cell_of[k][p][e] };
    let mut all: [Vec<At>; 2] = [Vec::new(), Vec::new()];
    for (p, list) in all.iter_mut().enumerate() {
        for k in 0..src.measures.len() {
            for e in 0..events_of(src, &slots, k, p).len() {
                list.push(at(p, k, e));
            }
        }
    }
    let ev = |a: &At| &events_of(src, &slots, a.measure, a.p)[a.event];

    // Ties: a main chord and the next main event of its player, adjacent in time, sharing a
    // tied sound.
    let mut links: Vec<(usize, usize, usize)> = Vec::new();
    let mut tied_in: Vec<[Vec<Sound>; 2]> = vec![[Vec::new(), Vec::new()]; cells.len()];
    for (p, list) in all.iter().enumerate() {
        let main: Vec<&At> = list.iter().filter(|a| ev(a).grace.is_none()).collect();
        for w in main.windows(2) {
            let (x, y) = (w[0], w[1]);
            let (ex, ey) = (ev(x), ev(y));
            let (EventKind::Chord(hx), EventKind::Chord(hy)) = (&ex.kind, &ey.kind) else { continue };
            let adjacent = (x.measure == y.measure && end_of(ex) == ey.onset)
                || (y.measure == x.measure + 1 && end_of(ex) == src.measures[x.measure].length && ey.onset.is_zero());
            let tied: Vec<Sound> = hx.iter().filter(|h| h.tie && hy.iter().any(|g| g.sound == h.sound)).map(|h| h.sound).collect();
            if adjacent && !tied.is_empty() {
                links.push((p, x.cell, y.cell));
                if x.cell != y.cell {
                    tied_in[y.cell][p].extend(tied);
                    tied_in[y.cell][p].sort();
                }
            }
        }
    }

    // Ordinary and phrasing slurs pair independently; dynamic spanners keep their own slot.
    let mut spans: Vec<Span> = Vec::new();
    let side_of = |a: At, phrasing: bool| ev(&a).marks.iter().find_map(|m| match (phrasing, m) {
        (false, Mark::SlurStart { side }) | (true, Mark::PhrasingStart { side }) => Some(*side),
        _ => None,
    }).unwrap_or(Side::Auto);
    for list in &all {
        let mut glissando: Option<At> = None;
        let mut slur: [Option<At>; 2] = [None, None];
        let mut dynamic: Option<At> = None;
        let mut trill: Option<At> = None;
        for a in list {
            let e = ev(a);
            if let Some(start) = glissando.take() {
                spans.push(Span { kind: SpanKind::Glissando, side: Side::Auto, start, end: Some(*a) });
                links.push((start.p, start.cell, a.cell));
            }
            if e.marks.contains(&Mark::Glissando) { glissando = Some(*a); }
            // Invisible attachments have the same written span semantics as visible notes.
            // Otherwise different spacer ends both look unclosed and an unequal twin hides.
            for (k, open) in slur.iter_mut().enumerate() {
                let phrasing = k == 1;
                let kind = if phrasing { SpanKind::Phrasing } else { SpanKind::Slur };
                let end = if phrasing { Mark::PhrasingEnd } else { Mark::SlurEnd };
                if e.marks.contains(&end) {
                    if let Some(s) = open.take() {
                        spans.push(Span { kind, side: side_of(s, phrasing), start: s, end: Some(*a) });
                    }
                }
                let starts = e.marks.iter().any(|m| matches!((phrasing, m),
                    (false, Mark::SlurStart { .. }) | (true, Mark::PhrasingStart { .. })));
                if starts && open.is_none() {
                    *open = Some(*a);
                }
            }
            if e.marks.contains(&Mark::TrillEnd) {
                if let Some(s) = trill.take() {
                    let side = ev(&s).marks.iter().find_map(|m| match m { Mark::TrillStart { side } => Some(*side), _ => None }).unwrap_or(Side::Auto);
                    spans.push(Span { kind: SpanKind::Trill, side, start: s, end: Some(*a) });
                }
            }
            if e.marks.iter().any(|m| matches!(m, Mark::TrillStart { .. })) && trill.is_none() { trill = Some(*a); }
            if e.marks.iter().any(spanner_mark) {
                if let Some(s) = dynamic.take() {
                    spans.push(Span { kind: SpanKind::Dynamic, side: Side::Auto, start: s, end: Some(*a) });
                }
                if e.marks.iter().any(|m| matches!(m, Mark::HairpinStart { .. } | Mark::TextSpan { .. })) {
                    dynamic = Some(*a);
                }
            }
        }
        for (k, open) in slur.into_iter().enumerate() {
            let phrasing = k == 1;
            let kind = if phrasing { SpanKind::Phrasing } else { SpanKind::Slur };
            spans.extend(open.map(|s| Span { kind, side: side_of(s, phrasing), start: s, end: None }));
        }
        spans.extend(dynamic.map(|s| Span { kind: SpanKind::Dynamic, side: Side::Auto, start: s, end: None }));
        if let Some(s) = trill {
            let side = ev(&s).marks.iter().find_map(|m| match m { Mark::TrillStart { side } => Some(*side), _ => None }).unwrap_or(Side::Auto);
            spans.push(Span { kind: SpanKind::Trill, side, start: s, end: None });
        }
    }

    Raw { slots, cells, links, tied_in, spans }
}

/// Applies the rules until nothing changes. Every rule only turns one voice into two, so this
/// ends.
fn settle(raw: &mut Raw, src: &Piece) {
    loop {
        let mut changed = short_runs(&mut raw.cells);
        changed |= tie_into_unison(&mut raw.cells, &raw.tied_in);
        changed |= tie_closure(&mut raw.cells, &raw.links);
        changed |= mark_rule(&mut raw.cells, src, &raw.slots);
        changed |= span_closure(&mut raw.cells, &raw.spans, src, &raw.slots);
        changed |= spanned_unison(&mut raw.cells, &raw.spans, src, &raw.slots);
        if !changed {
            break;
        }
    }
}

fn combine_pair(src: &Piece, notated: &Notated, pair: &Found, out: &mut Piece) -> Applied {
    let voices = pair.voices;
    let mut r = raw(src, notated, voices);
    settle(&mut r, src);
    let labels = labels(&r.cells, src, &r.slots);
    let time = shares(&r.cells);
    emit(out, &r.cells, &r.slots, &labels, &closing(&r.cells, &r.spans));

    // Merge the second player's staff into the first one's, and name the shown staff.
    let [a, b] = pair.staves;
    out.staves[b].merged_into = Some(a);
    for v in out.voices.iter_mut().filter(|v| v.staff == b) {
        v.staff = a;
    }
    out.staves[a].name = pair.name.clone();
    out.staves[a].short_name = pair.short.clone();

    Applied {
        streams: [src.voices[voices[0]].stream.clone(), src.voices[voices[1]].stream.clone()],
        staves: pair.staves,
        name: pair.name.clone(),
        short: pair.short.clone(),
        auto: pair.auto,
        time,
    }
}

/// Labels: the first main note of a unison or solo run, after a change of state or a whole
/// measure of rest. As (measure, player, event, label).
fn labels(cells: &[Cell], piece: &Piece, slots: &[[Option<usize>; 2]]) -> Vec<(usize, usize, usize, PartLabel)> {
    let mut out = Vec::new();
    let mut last: Option<State> = None;
    let mut rested = false;
    for r in runs(cells) {
        let state = cells[r.start].state;
        match state {
            State::Rest => {
                let mut per_measure: Vec<(usize, Frac)> = Vec::new();
                for c in &cells[r.clone()] {
                    match per_measure.last_mut() {
                        Some((k, t)) if *k == c.measure => *t = add(*t, c.len()),
                        _ => per_measure.push((c.measure, c.len())),
                    }
                }
                rested |= per_measure.iter().any(|&(k, t)| t == piece.measures[k].length);
            }
            State::Apart => {
                last = Some(state);
                rested = false;
            }
            State::Unison | State::Solo1 | State::Solo2 => {
                if last != Some(state) || rested {
                    let (p, label) = match state {
                        State::Unison => (0, PartLabel::ADue),
                        State::Solo1 => (0, PartLabel::First),
                        _ => (1, PartLabel::Second),
                    };
                    // The first main note; grace notes only when the run has none.
                    let chords: Vec<(usize, usize, bool)> = cells[r.clone()]
                        .iter()
                        .flat_map(|c| {
                            let evs = events_of(piece, slots, c.measure, p);
                            c.events[p]
                                .iter()
                                .filter(|&&e| matches!(evs[e].kind, EventKind::Chord(_)))
                                .map(move |&e| (c.measure, e, evs[e].grace.is_some()))
                        })
                        .collect();
                    let first = chords.iter().find(|c| !c.2).or(chords.first()).map(|&(k, e, _)| (k, e));
                    if let Some((k, e)) = first {
                        out.push((k, p, e, label));
                    }
                }
                last = Some(state);
                rested = false;
            }
        }
    }
    out
}

fn shares(cells: &[Cell]) -> Shares {
    let mut s = Shares { rest: Frac::ZERO, solo: Frac::ZERO, unison: Frac::ZERO, apart: Frac::ZERO };
    for c in cells {
        let slot = match c.state {
            State::Rest => &mut s.rest,
            State::Solo1 | State::Solo2 => &mut s.solo,
            State::Unison => &mut s.unison,
            State::Apart => &mut s.apart,
        };
        *slot = add(*slot, c.len());
    }
    s
}

/// Writes the cells' outcome into the output piece: `sub`s, spacers for hidden events (keeping
/// only `\!`, and one where they close a printed spanner: `closing`), the hidden events' tuplets
/// and grace groups removed, the labels.
fn emit(
    out: &mut Piece,
    cells: &[Cell],
    slots: &[[Option<usize>; 2]],
    labels: &[(usize, usize, usize, PartLabel)],
    closing: &[(usize, usize, usize)],
) {
    let mut gone: Vec<[Vec<bool>; 2]> = slots
        .iter()
        .enumerate()
        .map(|(k, s)| {
            let n = |p: usize| s[p].map_or(0, |x| out.measures[k].voices[x].events.len());
            [vec![false; n(0)], vec![false; n(1)]]
        })
        .collect();
    for c in cells {
        for p in 0..2 {
            let Some(slot) = slots[c.measure][p] else { continue };
            let events = &mut out.measures[c.measure].voices[slot].events;
            match c.emit(p) {
                Emit::Kept(s) => {
                    for &i in &c.events[p] {
                        events[i].sub = s;
                    }
                }
                Emit::Gone => {
                    for &i in &c.events[p] {
                        let e = &mut events[i];
                        e.kind = EventKind::Spacer;
                        e.beam = None;
                        e.beam_holds = false;
                        e.marks.retain(|m| matches!(m, Mark::HairpinEnd | Mark::TrillEnd));
                        if !e.marks.contains(&Mark::HairpinEnd) && closing.contains(&(c.measure, p, i)) {
                            e.marks.push(Mark::HairpinEnd);
                        }
                        e.part_label = None;
                        gone[c.measure][p][i] = true;
                    }
                }
            }
        }
    }
    for (k, s) in slots.iter().enumerate() {
        for p in 0..2 {
            let Some(slot) = s[p] else { continue };
            let g = &gone[k][p];
            out.measures[k].voices[slot].tuplets.retain(|t| !(t.first..=t.last).all(|i| g.get(i).copied().unwrap_or(true)));
            out.measures[k].voices[slot].grace_groups.retain(|t| !(t.first..=t.last).all(|i| g.get(i).copied().unwrap_or(true)));
        }
    }
    for &(k, p, e, label) in labels {
        if let Some(slot) = slots[k][p] {
            out.measures[k].voices[slot].events[e].part_label = Some(label);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::front;

    /// A staff of a generated score: names, stream, the assembly's opening, bars.
    struct St {
        name: &'static str,
        short: &'static str,
        stream: &'static str,
        head: &'static str,
        bars: Vec<&'static str>,
    }

    const TREBLE: &str = "\\clef treble \\key c \\major \\time 4/4";

    fn st(name: &'static str, short: &'static str, stream: &'static str, bars: &[&'static str]) -> St {
        St { name, short, stream, head: TREBLE, bars: bars.to_vec() }
    }

    fn staff_line(s: &St) -> String {
        format!("\\new Staff \\with {{ instrumentName = \"{}\" shortInstrumentName = \"{}\" }} \\{}\n", s.name, s.short, s.stream)
    }

    /// A strict score of `staves`; `body` replaces the plain staff list inside `\score`, `extra`
    /// goes before it (verses).
    fn score_with(staves: &[St], body: Option<String>, extra: &str) -> Piece {
        let mut src = String::from("\\version \"2.26.0\"\n\\language \"english\"\n\\header { tagline = ##f }\n");
        for s in staves {
            for (k, b) in s.bars.iter().enumerate() {
                src.push_str(&format!("{}.{} = {{ {b} }}\n", s.stream, k + 1));
            }
        }
        for s in staves {
            let refs: String = (1..=s.bars.len()).map(|k| format!("\\{}.{k} | ", s.stream)).collect();
            src.push_str(&format!("{} = {{ {} {refs}\\bar \"|.\" }}\n", s.stream, s.head));
        }
        src.push_str(extra);
        let plain: String = staves.iter().map(staff_line).collect();
        let body = body.unwrap_or_else(|| format!("<< {plain} >>"));
        src.push_str(&format!("\\score {{ {body} \\layout {{}} \\midi {{}} }}\n"));
        front::build(&src).unwrap_or_else(|e| panic!("{e}\n{src}")).0
    }

    fn score(staves: &[St]) -> Piece {
        score_with(staves, None, "")
    }

    fn flutes(a: &[&'static str], b: &[&'static str]) -> Piece {
        score(&[st("Flute 1", "Fl. 1", "fa", a), st("Flute 2", "Fl. 2", "fb", b)])
    }

    fn auto() -> Spec {
        Spec { auto: true, ..Spec::default() }
    }

    fn explicit(a: &str, b: &str) -> Spec {
        Spec { pairs: vec![PairSpec { streams: [a.into(), b.into()], name: None, short: None }], ..Spec::default() }
    }

    /// The cells of the pair on voices 0 and 1, settled or as classified: measures split by
    /// `|`, cells by spaces; R rest, 1 and 2 solo, U unison, A apart.
    fn states(piece: &Piece, settled: bool) -> String {
        let mut r = raw(piece, &notation::notate(piece), [0, 1]);
        if settled {
            settle(&mut r, piece);
        }
        let mut out = String::new();
        for (i, c) in r.cells.iter().enumerate() {
            if i > 0 {
                out.push_str(if r.cells[i - 1].measure == c.measure { " " } else { " | " });
            }
            out.push(match c.state {
                State::Rest => 'R',
                State::Solo1 => '1',
                State::Solo2 => '2',
                State::Unison => 'U',
                State::Apart => 'A',
            });
        }
        out
    }

    fn codes(piece: &Piece, spec: &Spec) -> Vec<&'static str> {
        apply(piece, spec).warnings.iter().map(|w| w.code).collect()
    }

    /// The labels of a combined piece: (bar, stream, event, label).
    fn labels_of(c: &Combined) -> Vec<(u32, String, usize, PartLabel)> {
        let mut out = Vec::new();
        for m in &c.piece.measures {
            for vm in &m.voices {
                for (i, e) in vm.events.iter().enumerate() {
                    if let Some(l) = e.part_label {
                        out.push((m.label, c.piece.voices[vm.voice].stream.clone(), i, l));
                    }
                }
            }
        }
        out
    }

    #[test]
    fn cells_are_cut_only_where_both_players_have_a_boundary() {
        let p = flutes(&["c''2 d''2"], &["c''4 c''4 d''2"]);
        assert_eq!(states(&p, false), "A U");
    }

    #[test]
    fn cells_never_cut_a_tuplet_or_a_beam_group() {
        // Both players have a boundary at 1/3, inside both triplets.
        let p = flutes(&["\\tuplet 3/2 { c''4 d''4 e''4 } f''2"], &["\\tuplet 3/2 { c''2 e''4 } f''2"]);
        assert_eq!(states(&p, false), "A U");
        // Both have a boundary at 1/4, inside the first player's beam.
        let p = flutes(&["c''8 d''8 e''8 f''8 g''2"], &["c''4 e''8 f''8 g''2"]);
        assert_eq!(states(&p, false), "A U");
    }

    #[test]
    fn unison_needs_equal_grace_notes_and_tuplets() {
        let p = flutes(&["\\grace d''8 c''2 \\grace d''8 c''2"], &["\\grace d''8 c''2 c''2"]);
        assert_eq!(states(&p, false), "U A");
        // Equal notes, but one tuplet of six against two of three.
        let p = flutes(
            &["\\tuplet 6/4 { c''8 d''8 e''8 c''8 d''8 e''8 } f''2"],
            &["\\tuplet 3/2 { c''8 d''8 e''8 } \\tuplet 3/2 { c''8 d''8 e''8 } f''2"],
        );
        assert_eq!(states(&p, false), "A U");
        let p = flutes(&["\\tuplet 3/2 { c''8 d''8 e''8 } f''4 g''2"], &["\\tuplet 3/2 { c''8 d''8 e''8 } f''4 g''2"]);
        assert_eq!(states(&p, false), "U U U");
        // Marks and articulations are part of unison.
        let p = flutes(&["c''2-. d''2\\p"], &["c''2-. d''2\\f"]);
        assert_eq!(states(&p, false), "U A");
    }

    #[test]
    fn unison_keeps_grace_command_boundaries_and_hides_only_the_duplicate_groups() {
        let split = "\\acciaccatura { d''8 } \\acciaccatura { e''8 } c''1";
        let joined = "\\acciaccatura { d''8 e''8 } c''1";
        let p = flutes(&[split], &[joined]);
        assert_eq!(states(&p, false), "A", "equal notes with different implied slurs stay apart");
        let p = flutes(&[split], &[split]);
        assert_eq!(states(&p, false), "U");
        let c = apply(&p, &auto());
        let m = &c.piece.measures[0];
        assert_eq!((m.voices[0].grace_groups.len(), m.voices[1].grace_groups.len()), (2, 0));
        assert_eq!(crate::layout::slurs::collect(&c.piece, &notation::notate(&c.piece)).len(), 2);
    }

    #[test]
    fn rests_print_the_player_with_fewer_rests() {
        let p = flutes(&["c''2 r4 r4", "R1"], &["c''2 r2", "r2 r2"]);
        let r = raw(&p, &notation::notate(&p), [0, 1]);
        assert_eq!(states(&p, false), "U R | R");
        assert_eq!((r.cells[1].keeper, r.cells[2].keeper), (1, 0));
        let c = apply(&p, &auto());
        let m2 = &c.piece.measures[1];
        assert_eq!(m2.voices[0].events[0].kind, EventKind::MeasureRest);
        assert!(m2.voices[1].events.iter().all(|e| e.kind == EventKind::Spacer));
    }

    #[test]
    fn a_short_run_between_sounding_runs_becomes_two_voices() {
        let p = flutes(&["c''2 d''4 e''4"], &["c''2 r4 e''4"]);
        assert_eq!(states(&p, false), "U 1 U");
        assert_eq!(states(&p, true), "U A U");
        // A half note of solo stays one voice.
        let p = flutes(&["c''4 d''4 e''4 f''4"], &["c''4 r4 r4 f''4"]);
        assert_eq!(states(&p, true), "U 1 1 U");
        let c = apply(&p, &auto());
        let fa = |e: usize, l| (1, "fa".to_string(), e, l);
        assert_eq!(labels_of(&c), [fa(0, PartLabel::ADue), fa(1, PartLabel::First), fa(3, PartLabel::ADue)]);
        // A short run after a rest stays, with its label.
        let p = flutes(&["r2 c''4 d''8 e''8"], &["r2 c''4 f''8 g''8"]);
        assert_eq!(states(&p, true), "R U A");
        assert_eq!(labels_of(&apply(&p, &auto())), [fa(1, PartLabel::ADue)]);
    }

    #[test]
    fn a_hocket_prints_two_voices() {
        let p = flutes(&["c''8 r8 c''8 r8 c''8 r8 c''8 r8"], &["r8 d''8 r8 d''8 r8 d''8 r8 d''8"]);
        assert_eq!(states(&p, false), "1 2 1 2 1 2 1 2");
        // The first and last notes border on no sounding run before or after them.
        assert_eq!(states(&p, true), "1 A A A A A A 2");
    }

    #[test]
    fn a_tie_into_two_voices_makes_its_cells_two_voices_across_the_bar_line() {
        let p = flutes(&["c''2 d''2~", "d''2 e''2"], &["c''2 d''2~", "d''4 c''4 e''2"]);
        assert_eq!(states(&p, false), "U U | A U");
        assert_eq!(states(&p, true), "U A | A U");
        // A solo tied into the bar where the other player enters stays one voice.
        let p = flutes(&["c''1~", "c''2 d''2"], &["R1", "r2 d''2"]);
        assert_eq!(states(&p, true), "1 | 1 U");
        let c = apply(&p, &auto());
        let fa = |bar, e, l| (bar, "fa".to_string(), e, l);
        assert_eq!(labels_of(&c), [fa(1, 0, PartLabel::First), fa(2, 1, PartLabel::ADue)]);
        // The second player's tie from its solo into a unison would end on a hidden note.
        let p = flutes(&["R1", "c''2 e''2"], &["c''1~", "c''2 e''2"]);
        assert_eq!(states(&p, false), "2 | U U");
        assert_eq!(states(&p, true), "A | A U");
    }

    /// One player holds a note into a unison the other attacks: as one voice the attack would
    /// print as a tied continuation, so both cells print two voices (as when the other holds).
    #[test]
    fn a_tie_into_a_unison_the_other_player_attacks_makes_two_voices() {
        let p = flutes(&["c''2~ c''2"], &["r2 c''2"]);
        assert_eq!((states(&p, false), states(&p, true)), ("1 U".into(), "A A".into()));
        let p = flutes(&["c''1~", "c''2 d''2"], &["R1", "c''2 d''2"]);
        assert_eq!((states(&p, false), states(&p, true)), ("1 | U U".into(), "A | A U".into()));
        let c = apply(&p, &auto());
        let m = &c.piece.measures[1];
        assert_eq!((m.voices[0].events[0].sub, m.voices[1].events[0].sub), (1, 2));
        assert!(matches!(m.voices[1].events[0].kind, EventKind::Chord(_)));
        // Both players tied in: one voice.
        let p = flutes(&["c''2~ c''2"], &["c''2~ c''2"]);
        assert_eq!(states(&p, true), "U U");
    }

    /// A unison under one player's hairpin, crescendo or slur would read as both players': two
    /// voices, unless the other player has a spanner of that sort open over it too.
    #[test]
    fn a_unison_under_one_players_spanner_makes_two_voices() {
        let p = flutes(&["c''2\\< e''2", "g''1\\f"], &["c''2 e''2", "g''1\\f"]);
        assert_eq!((states(&p, false), states(&p, true)), ("A U | U".into(), "A A | U".into()));
        let p = flutes(&["c''2\\cresc e''2", "g''1\\f"], &["c''2 e''2", "g''1\\f"]);
        assert_eq!(states(&p, true), "A A | U");
        // The second player's slur over the first one's unison notes.
        let p = flutes(&["r2 e''2", "f''1"], &["c''4( d''4 e''2", "f''1)"]);
        assert_eq!((states(&p, false), states(&p, true)), ("2 U | A".into(), "2 A | A".into()));
        // An earlier note of the end's own cell lies under the hairpin too.
        let p = flutes(&["c''4\\< d''8 e''8\\f f''2"], &["c''4 d''8 e''8\\f f''2"]);
        assert_eq!(states(&p, true), "A A U");
        // The same hairpin in both players, or crescendos started apart: the unison under them
        // stays. A crescendo against a diminuendo does not.
        let p = flutes(&["c''2\\< e''2", "g''1\\f"], &["d''2\\< e''2", "g''1\\f"]);
        assert_eq!(states(&p, true), "A U | U");
        let p = flutes(&["c''4\\< d''4 e''2", "g''1\\f"], &["b'4 d''4\\cresc e''2", "g''1\\f"]);
        assert_eq!(states(&p, true), "A A U | U");
        let p = flutes(&["c''4\\< d''4 e''2", "g''1\\f"], &["b'4\\> d''4 e''2", "g''1\\f"]);
        assert_eq!(states(&p, true), "A A A | U");
        // A slur never closed is not drawn.
        let p = flutes(&["c''2( e''2", "g''1"], &["d''2 e''2", "g''1"]);
        assert_eq!(states(&p, true), "A U | U");
    }

    /// A pedal mark on a hidden event is never hidden, even behind an equal twin; a staff with a
    /// pedal voice does not combine (the two pedal lines would stack, nothing telling whose each
    /// is).
    #[test]
    fn pedal_marks_print_two_voices_and_pedal_voices_two_staves() {
        let p = flutes(&["c''1\\sustainOn", "d''1\\sustainOff"], &["c''1\\sustainOn", "d''1\\sustainOff"]);
        assert_eq!((states(&p, false), states(&p, true)), ("U | U".into(), "A | A".into()));
        let pedal = |stream: &'static str| St { name: "", short: "", stream, head: "", bars: vec!["s2\\sustainOn s2\\sustainOff"] };
        let staves = [
            st("Vibraphone 1", "Vib. 1", "va", &["c''2 d''2"]),
            pedal("pa"),
            st("Vibraphone 2", "Vib. 2", "vb", &["c''2 d''2"]),
            pedal("pb"),
        ];
        let body = "<< \\new Staff \\with { instrumentName = \"Vibraphone 1\" } << \\new Voice \\va \\new Voice \\pa >> \
                    \\new Staff \\with { instrumentName = \"Vibraphone 2\" } << \\new Voice \\vb \\new Voice \\pb >> >>";
        let p = score_with(&staves, Some(body.to_string()), "");
        assert!(p.voices.iter().filter(|v| v.pedal).count() == 2, "{:?}", p.voices);
        assert_eq!(codes(&p, &explicit("va", "vb")), ["combine.voices"]);
        assert!(apply(&p, &explicit("va", "vb")).pairs.is_empty());
    }

    /// A breath mark or caesura in one player's part makes the cell two voices, as an
    /// articulation does (`same_event` compares the marks); the same sign in both stays one
    /// voice, which shows it.
    #[test]
    fn a_breath_in_one_player_makes_two_voices() {
        let p = flutes(&["c''2 \\breathe d''2"], &["c''2 d''2"]);
        assert_eq!(states(&p, true), "A U");
        let p = flutes(&["c''2 \\caesura d''2"], &["c''2 \\caesura d''2"]);
        assert_eq!(states(&p, true), "U U");
        let m = &apply(&p, &auto()).piece.measures[0];
        assert_eq!(m.voices[0].events[0].marks, [Mark::Breath(crate::ir::BreathKind::Caesura)]);
        assert!(m.voices[1].events.iter().all(|e| e.kind == EventKind::Spacer && e.marks.is_empty()));
    }

    #[test]
    fn a_hidden_rest_with_a_mark_makes_two_voices_except_for_a_hairpin_end() {
        let p = flutes(&["e''2 f''2", "g''1", "g''1"], &["c''2\\< d''2", "r1\\!", "r1\\p"]);
        assert_eq!(states(&p, false), "A A | 1 | 1");
        assert_eq!(states(&p, true), "A A | 1 | A");
        let c = apply(&p, &auto());
        let hidden = &c.piece.measures[1].voices[1].events[0];
        assert_eq!((&hidden.kind, &hidden.marks), (&EventKind::Spacer, &vec![Mark::HairpinEnd]));
        // Equal rests: one prints, with its mark.
        let p = flutes(&["c''2 r2\\fermata"], &["c''2 r2\\fermata"]);
        assert_eq!(states(&p, true), "U R");
        let c = apply(&p, &auto());
        let m = &c.piece.measures[0];
        assert_eq!(m.voices[0].events[1].marks, [Mark::Articulation { name: "fermata".into(), side: crate::ir::Side::Auto }]);
        assert!(m.voices[1].events.iter().all(|e| e.kind == EventKind::Spacer && e.marks.is_empty()));
    }

    #[test]
    fn slurs_and_dynamic_spanners_keep_their_starts_and_ends() {
        // The second player's slur, hidden at its start, would end later than the first's.
        let p = flutes(&["c''4( d''4) e''4( f''4)"], &["c''4( d''4 e''4 g''4)"]);
        assert_eq!(states(&p, false), "U A A A");
        assert_eq!(states(&p, true), "A A A A");
        // Ending at the same time is enough.
        let p = flutes(&["c''4( d''4 e''4 f''4)"], &["c''4( d''4 e''4 g''4)"]);
        assert_eq!(states(&p, true), "U U U A");
        // A shown slur would end on a hidden note.
        let p = flutes(&["e''4 f''4( g''2)"], &["c''4( d''4 g''2)"]);
        assert_eq!(states(&p, false), "A A U");
        assert_eq!(states(&p, true), "A A A");
        // The same for hairpins.
        let p = flutes(&["c''2\\< d''2\\!"], &["c''2\\< d''4 e''4\\!"]);
        assert_eq!(states(&p, false), "U A");
        assert_eq!(states(&p, true), "A A");
        // A shown hairpin may end on a hidden event: at a `\!`, a dynamic or the next spanner.
        for end in ["\\!", "\\f", "\\>", "\\f\\>", "\\!\\p"] {
            let last: &'static str = Box::leak(format!("g''1{end}").into_boxed_str());
            let p = flutes(&["c''2\\< e''2", last], &["d''2\\< c''2", last]);
            assert_eq!(states(&p, true), "A A | U", "{end}");
        }
    }

    /// The hidden twin's spacer keeps a `\!` exactly where it ends a printed hairpin or
    /// crescendo; its other marks go (the printed twin shows them).
    #[test]
    fn a_hidden_end_of_a_shown_hairpin_keeps_a_hairpin_end() {
        let hidden = |a: &[&'static str], b: &[&'static str]| {
            let c = apply(&flutes(a, b), &auto());
            let m = c.piece.measures.last().unwrap();
            let e = &m.voices[1].events[0];
            assert_eq!(e.kind, EventKind::Spacer, "{a:?}");
            e.marks.clone()
        };
        let end = vec![Mark::HairpinEnd];
        assert_eq!(hidden(&["c''2\\< e''2", "g''1->\\ff"], &["d''2\\< c''2", "g''1->\\ff"]), end);
        assert_eq!(hidden(&["c''2\\cresc e''2", "g''1\\ff"], &["d''2\\cresc c''2", "g''1\\ff"]), end);
        assert_eq!(hidden(&["c''2\\< e''2", "g''1\\>"], &["d''2\\< c''2", "g''1\\>"]), end);
        // Only the first player's hairpin is open: the second's twin needs no end.
        assert_eq!(hidden(&["c''2\\< e''2", "g''1\\ff"], &["d''2 c''2", "g''1\\ff"]), []);
        // A hairpin hidden from its start ends with the twin's.
        assert_eq!(hidden(&["g''1\\<", "g''1\\ff"], &["g''1\\<", "g''1\\ff"]), []);
        // A crescendo apart, closed by a unison accent and dynamic on the downbeat.
        let p = flutes(&["r2 e''2\\f\\<", "g''2->\\ff a''2"], &["r2 c''2\\f\\<", "g''2->\\ff a''2"]);
        assert_eq!((states(&p, false), states(&p, true)), ("R A | U U".into(), "R A | U U".into()));
        let fa = |bar, e, l| (bar, "fa".to_string(), e, l);
        assert_eq!(labels_of(&apply(&p, &auto())), [fa(2, 0, PartLabel::ADue)]);
    }

    #[test]
    fn unison_hides_the_second_player_and_its_tuplets() {
        let p = flutes(&["\\tuplet 3/2 { c''8 d''8 e''8 } f''4 g''2"], &["\\tuplet 3/2 { c''8 d''8 e''8 } f''4 g''2"]);
        let c = apply(&p, &auto());
        let m = &c.piece.measures[0];
        assert_eq!((m.voices[0].tuplets.len(), m.voices[1].tuplets.len()), (1, 0));
        assert!(m.voices[0].events.iter().all(|e| matches!(e.kind, EventKind::Chord(_)) && e.sub == 0));
        assert!(m.voices[1].events.iter().all(|e| e.kind == EventKind::Spacer));
        // Sources stay.
        for (a, b) in m.voices[1].events.iter().zip(&p.measures[0].voices[1].events) {
            assert_eq!(a.src, b.src);
        }
    }

    #[test]
    fn two_voices_and_one_voice_share_a_bar() {
        let p = flutes(&["R1", "c''4 e''4 g''4 a''8 b''8"], &["R1", "r4 e''4 g''4 f''8 g''8"]);
        assert_eq!(states(&p, true), "R | 1 U U A");
        let c = apply(&p, &auto());
        let fa = |e, l| (2, "fa".to_string(), e, l);
        assert_eq!(labels_of(&c), [fa(0, PartLabel::First), fa(1, PartLabel::ADue)]);
        let m = &c.piece.measures[1];
        let subs = |v: usize| m.voices[v].events.iter().map(|e| e.sub).collect::<Vec<_>>();
        assert_eq!((subs(0), subs(1)), (vec![0, 0, 0, 1, 1], vec![0, 0, 0, 2, 2]));
        assert!(m.voices[1].events[..3].iter().all(|e| e.kind == EventKind::Spacer));
    }

    #[test]
    fn every_refusal_has_its_code() {
        let fl = |name, stream| st(name, "", stream, &["c''1"]);
        // A stream that is not there; staves that are not neighbours.
        let p = score(&[fl("Flute 1", "fa"), fl("Oboe", "ob"), fl("Flute 2", "fb")]);
        assert_eq!(codes(&p, &explicit("fa", "nope")), ["combine.stream"]);
        assert_eq!(codes(&p, &explicit("fa", "fb")), ["combine.adjacent"]);
        assert_eq!(codes(&p, &auto()), Vec::<&str>::new());
        // A group boundary between them, a brace, a group of exactly the pair.
        let two = [fl("Flute 1", "fa"), fl("Flute 2", "fb")];
        let lines: Vec<String> = two.iter().map(staff_line).collect();
        for body in [
            format!("<< \\new StaffGroup << {} >> {} >>", lines[0], lines[1]),
            format!("\\new PianoStaff << {} {} >>", lines[0], lines[1]),
            format!("\\new StaffGroup << {} {} >>", lines[0], lines[1]),
        ] {
            let p = score_with(&two, Some(body.clone()), "");
            assert_eq!(codes(&p, &explicit("fa", "fb")), ["combine.group"], "{body}");
            assert_eq!(codes(&p, &auto()), ["combine.group"], "{body}");
        }
        // A drum staff.
        let src = "\\version \"2.26.0\"\n\\language \"english\"\n\\header { tagline = ##f }\n\
                   fa.1 = { c''1 }\ndr.1 = \\drummode { bd4 sn4 bd4 sn4 }\n\
                   fa = { \\clef treble \\key c \\major \\time 4/4 \\fa.1 | \\bar \"|.\" }\n\
                   drumsPart = { \\time 4/4 \\dr.1 | \\bar \"|.\" }\n\
                   \\score { << \\new Staff \\fa \\new DrumStaff \\drumsPart >> \\layout {} \\midi {} }\n";
        let p = front::build(src).unwrap_or_else(|e| panic!("{e}")).0;
        // Streams are bar-variable prefixes (`dr`), not assembly names (`drumsPart`).
        assert_eq!(codes(&p, &explicit("fa", "drumsPart")), ["combine.stream"]);
        assert_eq!(codes(&p, &explicit("fa", "dr")), ["combine.kind"]);
        // Two voices on a staff; a voice role.
        let three = [fl("Flute 1", "fa"), fl("Flute 2", "fb"), fl("Flute 3", "fc")];
        let body = format!(
            "<< \\new Staff << \\new Voice = \"fa\" \\fa \\new Voice = \"fc\" \\fc >> {} >>",
            staff_line(&three[1])
        );
        let p = score_with(&three, Some(body), "");
        assert_eq!(codes(&p, &explicit("fa", "fb")), ["combine.voices"]);
        let p = score(&[St { head: "\\voiceOne \\clef treble \\key c \\major \\time 4/4", ..fl("Flute 1", "fa") }, fl("Flute 2", "fb")]);
        assert_eq!(codes(&p, &auto()), ["combine.voices"]);
        // Two voices in a bar.
        let p = flutes(&["c''1", "<< { c''2 d''2 } \\\\ { a'2 b'2 } >>"], &["c''1", "c''1"]);
        let c = apply(&p, &auto());
        assert_eq!(c.warnings.iter().map(|w| w.code).collect::<Vec<_>>(), ["combine.polyphony"]);
        assert!(c.warnings[0].message.contains("fa.2"), "{}", c.warnings[0].message);
        // Lyrics.
        let body = format!(
            "<< \\new Staff \\with {{ instrumentName = \"Flute 1\" }} << \\new Voice = \"fa\" \\fa >> \\new Lyrics \\lyricsto \"fa\" \\verse {} >>",
            staff_line(&two[1])
        );
        let p = score_with(&two, Some(body), "verse = \\lyricmode { la }\n");
        assert_eq!(codes(&p, &auto()), ["combine.lyrics"]);
        // Clef or key, at the start, in a bar, by key.
        let low = St { head: "\\clef bass \\key c \\major \\time 4/4", ..fl("Flute 2", "fb") };
        assert_eq!(codes(&score(&[fl("Flute 1", "fa"), low]), &auto()), ["combine.clef"]);
        let p = flutes(&["c''1", "c''1", "c''1"], &["c''1", "c''2 \\clef bass c2", "c1"]);
        let c = apply(&p, &auto());
        assert_eq!(c.warnings.iter().map(|w| w.code).collect::<Vec<_>>(), ["combine.clef"]);
        assert!(c.warnings[0].message.contains("bar 2"), "{}", c.warnings[0].message);
        let keyed = St { head: "\\clef treble \\key g \\major \\time 4/4", ..fl("Flute 2", "fb") };
        assert_eq!(codes(&score(&[fl("Flute 1", "fa"), keyed]), &auto()), ["combine.clef"]);
        // A refused pair changes nothing.
        assert_eq!(apply(&p, &auto()).piece, p);
    }

    #[test]
    fn ottava_state_and_written_bracket_starts_must_match_before_combining() {
        for (a,b) in [
            (r"\ottava #1 c'''1", r"c'''1"),
            (r"c'''2 \ottava #1 d'''2", r"c'''2 d'''2"),
            (r"\ottava #1 c'''2 \ottava #1 d'''2", r"\ottava #1 c'''2 d'''2"),
        ] {
            let p = flutes(&[a], &[b]);
            assert_eq!(codes(&p, &auto()), ["combine.clef"]);
            assert_eq!(apply(&p, &auto()).piece, p);
        }
        let p = flutes(
            &[r"\ottava #1 c'''2 \ottava #0 d''2"],
            &[r"\ottava #1 e'''2 \ottava #0 f''2"],
        );
        let combined = apply(&p, &auto());
        assert!(combined.warnings.is_empty(), "{:?}", combined.warnings);
        assert_eq!(combined.pairs.len(), 1);
        assert_eq!(combined.piece.measures[0].ottava_changes, p.measures[0].ottava_changes);
    }

    #[test]
    fn a_pair_left_on_two_staves_warns_once() {
        let pairs = |list: &[[&str; 2]], auto: bool| Spec {
            auto,
            pairs: list.iter().map(|[a, b]| PairSpec { streams: [(*a).into(), (*b).into()], name: None, short: None }).collect(),
            skip: Vec::new(),
        };
        // Refused as listed, and the same staves found by name: the explicit warning only.
        let low = St { head: "\\clef bass \\key c \\major \\time 4/4", ..st("Flute 2", "Fl. 2", "fb", &["c1"]) };
        let p = score(&[st("Flute 1", "Fl. 1", "fa", &["c''1"]), low]);
        let out = apply(&p, &pairs(&[["fa", "fb"]], true));
        assert_eq!(out.warnings.iter().map(|w| w.code).collect::<Vec<_>>(), ["combine.clef"]);
        assert_eq!(out.warnings[0].at.as_deref(), Some("fa+fb"));
        assert!(out.pairs.is_empty() && out.piece == p);
        // Listed twice, in either order.
        assert_eq!(codes(&p, &pairs(&[["fa", "fb"], ["fb", "fa"]], false)), ["combine.clef"]);
        assert_eq!(codes(&p, &pairs(&[["fa", "nope"], ["nope", "fa"]], true)), ["combine.stream", "combine.clef"]);
        // A pair listed twice combines once, without a warning.
        let p = flutes(&["c''1"], &["e''1"]);
        let out = apply(&p, &pairs(&[["fa", "fb"], ["fa", "fb"]], true));
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
        assert_eq!(out.pairs.len(), 1);
        // A stream taken by another pair is still refused, once.
        let c = |name, stream| st(name, "", stream, &["c''1"]);
        let p = score(&[c("Flute 1", "fa"), c("Flute 2", "fb"), c("Oboe", "ob")]);
        let out = apply(&p, &pairs(&[["fa", "fb"], ["fb", "ob"], ["ob", "fb"]], true));
        assert_eq!(out.warnings.iter().map(|w| w.code).collect::<Vec<_>>(), ["combine.stream"]);
        assert_eq!(out.pairs.len(), 1);
        // A refused explicit pair on other staves leaves a found pair alone.
        let out = apply(&p, &pairs(&[["fa", "ob"]], true));
        assert_eq!(out.warnings.iter().map(|w| w.code).collect::<Vec<_>>(), ["combine.adjacent"]);
        assert_eq!(out.pairs.iter().map(|a| a.staves).collect::<Vec<_>>(), [[0, 1]]);
    }

    #[test]
    fn automatic_pairs_are_winds_with_consecutive_numbers() {
        assert_eq!(auto_name("Flute 1", "Flute 2").as_deref(), Some("Flutes 1.2"));
        assert_eq!(auto_name("Horn in F 1", "Horn in F 2").as_deref(), Some("Horns in F 1.2"));
        assert_eq!(auto_name("Horn I", "Horn II").as_deref(), Some("Horns I.II"));
        assert_eq!(auto_name("Trumpet 3", "Trumpet 4").as_deref(), Some("Trumpets 3.4"));
        assert_eq!(auto_name("English Horn 1", "English Horn 2").as_deref(), Some("English Horns 1.2"));
        for (a, b) in [
            ("Violin I", "Violin II"),
            ("Violinen I", "Violinen II"),
            ("Violins I", "Violins II"),
            ("Trumpet 2", "Trumpet 3"),
            ("Flute 1", "Flute 3"),
            ("Flute 1", "Oboe 2"),
            ("Flute I", "Flute 2"),
            ("Flutes 1", "Flutes 2"),
            ("Flugelhorn 1", "Flugelhorn 2"),
            ("Soprano 1", "Soprano 2"),
            ("Flute", "Flute 2"),
        ] {
            assert_eq!(auto_name(a, b), None, "{a} / {b}");
        }
        assert_eq!(join_short("Fl. 1", "Fl. 2"), "Fl. 1.2");
        assert_eq!(join_short("Hn. I", "Hn. II"), "Hn. I.II");
        assert_eq!(join_short("Ob. 1", "E.H."), "Ob. 1, E.H.");
        assert_eq!([roman("IV"), roman("XII"), roman("IIII"), roman(""), roman("VX")], [Some(4), Some(12), None, None, None]);
    }

    #[test]
    fn names_of_whole_scores() {
        let c = |name, short, stream| st(name, short, stream, &["c''1"]);
        // Strings never pair, nor do German violins.
        for (a, b) in [("Violin I", "Violin II"), ("Violinen I", "Violinen II")] {
            let p = score(&[c(a, "", "va"), c(b, "", "vb")]);
            let out = apply(&p, &auto());
            assert!(out.pairs.is_empty() && out.warnings.is_empty() && out.piece == p, "{a}");
        }
        // Horns in F pair, with joined names.
        let p = score(&[c("Horn in F 1", "Hn. 1", "ha"), c("Horn in F 2", "Hn. 2", "hb")]);
        let out = apply(&p, &auto());
        assert_eq!(out.pairs.len(), 1);
        assert_eq!((out.pairs[0].name.as_deref(), out.pairs[0].short.as_deref()), (Some("Horns in F 1.2"), Some("Hn. 1.2")));
        assert_eq!(out.piece.staves[0].name.as_deref(), Some("Horns in F 1.2"));
        assert_eq!(out.piece.staves[1].merged_into, Some(0));
        assert_eq!(out.piece.voices[1].staff, 0);
        // A lone third trumpet stays alone, without a warning.
        let p = score(&[c("Trumpet 1", "Tpt. 1", "ta"), c("Trumpet 2", "Tpt. 2", "tb"), c("Trumpet 3", "Tpt. 3", "tc")]);
        let out = apply(&p, &auto());
        assert_eq!(out.pairs.iter().map(|a| a.streams.clone()).collect::<Vec<_>>(), [["ta".to_string(), "tb".to_string()]]);
        assert!(out.warnings.is_empty());
        assert_eq!(out.piece.staves[2], p.staves[2]);
        // A group of exactly the pair is refused.
        let two = [c("Flute 1", "Fl. 1", "fa"), c("Flute 2", "Fl. 2", "fb")];
        let body = format!("\\new StaffGroup << {} {} >>", staff_line(&two[0]), staff_line(&two[1]));
        let p = score_with(&two, Some(body), "");
        let out = apply(&p, &auto());
        assert!(out.pairs.is_empty());
        assert_eq!(out.warnings.iter().map(|w| w.code).collect::<Vec<_>>(), ["combine.group"]);
        // Explicit pairs: their names, else the players' names joined; they take their staves
        // first, and `skip` leaves a found pair alone.
        let horns = [
            c("Horn 1", "Hn. 1", "ha"),
            c("Horn 2", "Hn. 2", "hb"),
            c("Horn 3", "Hn. 3", "hc"),
            c("Horn 4", "Hn. 4", "hd"),
        ];
        let p = score(&horns);
        let spec = Spec { auto: true, ..explicit("hb", "hc") };
        let out = apply(&p, &spec);
        assert_eq!(out.pairs.len(), 1);
        assert_eq!((out.pairs[0].name.as_deref(), out.pairs[0].short.as_deref()), (Some("Horn 2, Horn 3"), Some("Hn. 2, Hn. 3")));
        let named = Spec {
            pairs: vec![PairSpec { streams: ["hb".into(), "hc".into()], name: Some("Horns".into()), short: Some("Hn.".into()) }],
            ..Spec::default()
        };
        assert_eq!(apply(&p, &named).piece.staves[1].name.as_deref(), Some("Horns"));
        let skip = Spec { auto: true, skip: vec![["hb".into(), "ha".into()]], ..Spec::default() };
        let out = apply(&p, &skip);
        assert_eq!(out.pairs.iter().map(|a| a.staves).collect::<Vec<_>>(), [[2, 3]]);
    }

    #[test]
    fn a_second_pass_changes_nothing() {
        let horns = [
            st("Horn 1", "Hn. 1", "ha", &["c''2 d''2"]),
            st("Horn 2", "Hn. 2", "hb", &["c''2 e''2"]),
            st("Horn 3", "Hn. 3", "hc", &["c''1"]),
            st("Horn 4", "Hn. 4", "hd", &["R1"]),
        ];
        let p = score(&horns);
        for spec in [auto(), explicit("hb", "hc"), Spec { auto: true, ..explicit("hc", "hd") }] {
            let once = apply(&p, &spec);
            assert!(!once.pairs.is_empty());
            let twice = apply(&once.piece, &spec);
            assert_eq!(twice.piece, once.piece);
            assert!(twice.pairs.is_empty() && twice.warnings.is_empty(), "{:?}", twice.warnings);
        }
    }
}
