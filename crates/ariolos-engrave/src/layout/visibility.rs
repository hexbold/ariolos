//! Which staves a system shows: all of them, or with the display setting `hide_empty`
//! ([`HideEmpty`], README, "The score view") only those that play in it. A staff another one
//! carries ([`crate::ir::Staff::merged_into`], combined player pairs) is never shown.
//!
//! A staff is busy in a measure when something is printed on it there besides rests, staff and
//! bar lines, clefs, keys and times:
//! - a note or grace note of any voice on it (pedal voices included);
//! - an event carrying a mark (a dynamic or fermata on a rest, a pedal mark on a spacer), except
//!   a `\!` or a slur's start or end, which print nothing of their own, and a breath mark or
//!   caesura, which after a rest marks no break in the staff's sound;
//! - a tuplet of notes or rests (one of spacers prints nothing);
//! - a slur from its start to its end, a hairpin, spelled-out crescendo or pedal line still open
//!   at the measure's start, or a lyric extender running through it, each tracked as the stage
//!   that draws it pairs them: [`super::slurs::pairs`] (closed slurs only are drawn);
//!   [`super::marks::spanners`], per stream and `<< \\ >>` branch: a hairpin or crescendo runs
//!   through the measures between its start and its end, and into its end's measure unless it
//!   ends at that measure's first moment (it stops at the bar line before it); one that nothing
//!   ends stops at its own bar line; `pedal_held_from`.
//!
//! A tie into a system ends on a note, so it needs no rule. A clef or key change alone does not
//! make a staff busy: it is not drawn, and the next system that shows the staff prints the clef
//! and key in effect at its start.
//!
//! A system shows the staves busy in any of its measures. The staves of a brace (piano, harp,
//! celesta) are shown together or not at all; a system in which every staff rests shows them
//! all. [`HideEmpty::AfterFirst`] shows every staff in the piece's first system; the endless strip
//! is one system, the first. Built once per engraving ([`super::Shared`]); it does not depend on
//! the staff size or the breaks.

use ariolos_score::frac::Frac;

use crate::ir::{Event, EventKind, GroupKind, Mark, Piece};

/// Hiding resting staves, a display setting (`hide_empty` of the project's setting).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HideEmpty {
    /// Every system shows every staff.
    #[default]
    Off,
    /// The first system of the piece shows every staff, the others the staves that play.
    AfterFirst,
    /// Every system shows the staves that play.
    All,
}

impl HideEmpty {
    pub const ALL: [HideEmpty; 3] = [HideEmpty::Off, HideEmpty::AfterFirst, HideEmpty::All];

    /// The setting's name (`off`, `after_first`, `all`).
    pub fn name(self) -> &'static str {
        match self {
            HideEmpty::Off => "off",
            HideEmpty::AfterFirst => "after_first",
            HideEmpty::All => "all",
        }
    }

    pub fn from_name(name: &str) -> Option<HideEmpty> {
        HideEmpty::ALL.into_iter().find(|h| h.name() == name)
    }
}

/// The staves each system shows ([`Visibility::shown`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Visibility {
    mode: HideEmpty,
    /// Staves the drawing has: the piece's, at least one.
    staves: usize,
    /// `[measure][staff]`: something is printed on the staff in the measure. Empty when the mode
    /// is [`HideEmpty::Off`].
    busy: Vec<Vec<bool>>,
    /// Per staff: the staff that carries it (never shown itself).
    merged: Vec<Option<usize>>,
    /// Per staff: first and last staff of the braces holding it (itself when none).
    unit: Vec<(usize, usize)>,
}

impl Visibility {
    pub fn new(piece: &Piece, mode: HideEmpty) -> Visibility {
        let staves = piece.staves.len().max(1);
        let merged: Vec<Option<usize>> = (0..staves)
            .map(|s| piece.staves.get(s).and_then(|st| st.merged_into).filter(|&t| t < staves && t != s))
            .collect();
        let mut unit: Vec<(usize, usize)> = (0..staves).map(|s| (s, s)).collect();
        for g in piece.groups.iter().filter(|g| g.kind == GroupKind::Brace && g.first <= g.last && g.last < staves) {
            for u in &mut unit[g.first..=g.last] {
                *u = (u.0.min(g.first), u.1.max(g.last));
            }
        }
        let busy = if mode == HideEmpty::Off { Vec::new() } else { busy(piece, staves) };
        Visibility { mode, staves, busy, merged, unit }
    }

    pub fn mode(&self) -> HideEmpty {
        self.mode
    }

    /// Something is printed on staff `staff` in measure `measure` (always false when the mode
    /// is [`HideEmpty::Off`], which does not look).
    pub fn busy(&self, measure: usize, staff: usize) -> bool {
        self.busy.get(measure).and_then(|row| row.get(staff)).copied().unwrap_or(false)
    }

    /// The staves the system of measures `first..=last` shows, top to bottom, by staff number;
    /// `index` is the system's number in the piece (0 = the first). Never empty. Without hiding
    /// and merged staves: every staff, `0..n`.
    pub fn shown(&self, first: usize, last: usize, index: usize) -> Vec<usize> {
        let drawn = |s: usize| self.merged[s].is_none();
        let every = || -> Vec<usize> {
            let all: Vec<usize> = (0..self.staves).filter(|&s| drawn(s)).collect();
            if all.is_empty() {
                vec![0]
            } else {
                all
            }
        };
        let hides = match self.mode {
            HideEmpty::Off => false,
            HideEmpty::AfterFirst => index > 0,
            HideEmpty::All => true,
        };
        if !hides {
            return every();
        }
        let mut on = vec![false; self.staves];
        for row in self.busy.iter().take(last.saturating_add(1)).skip(first) {
            for (s, &b) in row.iter().enumerate() {
                on[s] |= b;
            }
        }
        // A merged staff's music is on the staff that carries it.
        for s in 0..self.staves {
            if let (true, Some(t)) = (on[s], self.merged[s]) {
                on[t] = true;
            }
        }
        // Braces show all their staves or none.
        let mut shown = vec![false; self.staves];
        for s in (0..self.staves).filter(|&s| on[s]) {
            let (a, b) = self.unit[s];
            shown[a..=b].iter_mut().for_each(|x| *x = true);
        }
        let list: Vec<usize> = (0..self.staves).filter(|&s| shown[s] && drawn(s)).collect();
        if list.is_empty() {
            every()
        } else {
            list
        }
    }
}

/// `[measure][staff]` busy (module comment).
fn busy(piece: &Piece, staves: usize) -> Vec<Vec<bool>> {
    let voices = piece.voices.len();
    let staff_of = |v: usize| piece.voices.get(v).map_or(0, |v| v.staff).min(staves - 1);
    let mut busy = vec![vec![false; staves]; piece.measures.len()];
    for (v, first, last) in slurs(piece) {
        for row in busy.iter_mut().take(last + 1).skip(first) {
            row[staff_of(v)] = true;
        }
    }
    // Hairpins and spelled-out crescendos as marks.rs pairs them: drawn through the measures
    // after their start up to their end's, which they reach unless they end at its first moment.
    for sp in super::marks::spanners(piece) {
        let Some((ke, vi, ei)) = sp.end else { continue };
        let at_bar_line = piece.measures[ke].voices[vi].events[ei].onset == Frac::ZERO;
        let last = if at_bar_line { ke } else { ke + 1 };
        for row in busy.iter_mut().take(last).skip(sp.start.0 + 1) {
            row[staff_of(sp.voice)] = true;
        }
    }
    // Trill continuations keep their staff visible, including spans open to the piece's end.
    for tr in super::trills::collect(piece) {
        let end = tr.end.map_or(piece.measures.len(), |end| {
            end.measure + usize::from(!piece.measures[end.measure].voices[end.voice].events[end.event].onset.is_zero())
        });
        for row in busy.iter_mut().take(end).skip(tr.start.measure) { row[tr.staff.min(staves - 1)] = true; }
    }
    // Per stream: the pedal held down at the measure's start.
    let mut pedal = vec![false; voices];
    for (k, m) in piece.measures.iter().enumerate() {
        for v in 0..voices {
            if pedal[v] {
                busy[k][staff_of(v)] = true;
            }
        }
        for vm in &m.voices {
            let v = vm.voice;
            if v >= voices {
                continue;
            }
            let s = staff_of(v);
            let printed = |e: &Event| e.grace.is_none() && !matches!(e.kind, EventKind::Spacer);
            if vm.tuplets.iter().any(|t| vm.events.get(t.first..=t.last).is_some_and(|evs| evs.iter().any(printed))) {
                busy[k][s] = true;
            }
            // A breath mark after a rest marks no break in the staff's sound: alone it leaves the
            // staff empty.
            let drawn = |m: &Mark| !matches!(m, Mark::HairpinEnd | Mark::TrillEnd | Mark::SlurStart { .. } | Mark::SlurEnd | Mark::PhrasingStart { .. } | Mark::PhrasingEnd | Mark::Breath(_));
            if vm.events.iter().any(|e| matches!(e.kind, EventKind::Chord(_)) || e.marks.iter().any(drawn)) {
                busy[k][s] = true;
            }
            // A voice that visits the other staff of its piano keeps both: beams and slurs run
            // between them.
            for e in vm.events.iter().filter(|e| e.staff.is_some()) {
                busy[k][s] = true;
                busy[k][piece.staff_of(v, e).min(staves - 1)] = true;
            }
            // The pedal in time order.
            let mut order: Vec<usize> = (0..vm.events.len()).collect();
            order.sort_by(|&a, &b| vm.events[a].onset.cmp(&vm.events[b].onset));
            for e in order.into_iter().map(|i| &vm.events[i]) {
                if e.marks.contains(&Mark::SustainOn) {
                    pedal[v] = true;
                } else if e.marks.contains(&Mark::SustainOff) {
                    pedal[v] = false;
                }
            }
        }
    }
    // An extender runs from its syllable's measure to the end of the melisma.
    for line in &piece.lyrics {
        let s = line.staff.min(staves - 1);
        for syl in line.syllables.iter().filter(|syl| syl.extender && syl.melisma()) {
            for row in busy.iter_mut().take(syl.last.measure.saturating_add(1)).skip(syl.at.measure) {
                row[s] = true;
            }
        }
    }
    busy
}

/// The slurs [`super::slurs::collect_range`] draws, as (voice, first measure, last measure):
/// closed ones only ([`super::slurs::pairs`]).
fn slurs(piece: &Piece) -> Vec<(usize, usize, usize)> {
    super::slurs::pairs(piece).into_iter().filter_map(|(v, start, end)| end.map(|e| (v, start.0, e))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(src: &str) -> Piece {
        crate::front::build(src).unwrap_or_else(|e| panic!("{e}\n{src}")).0
    }

    /// Three single staves and a piano (staves 3 and 4) over four bars; `bars[s]` is staff `s`'s
    /// music bar by bar.
    fn score(bars: [[&str; 4]; 5]) -> Piece {
        let names = ["fa", "fb", "fc", "pu", "pl"];
        let mut src = String::from("\\version \"2.26.0\"\n\\language \"english\"\n\\header { tagline = ##f }\n");
        for (n, b) in names.iter().zip(&bars) {
            for (k, music) in b.iter().enumerate() {
                src.push_str(&format!("{n}.{} = {{ {music} }}\n", k + 1));
            }
        }
        for (s, n) in names.iter().enumerate() {
            let clef = if s == 4 { "bass" } else { "treble" };
            src.push_str(&format!("{n} = {{ \\clef {clef} \\key c \\major \\time 4/4 \\{n}.1 | \\{n}.2 | \\{n}.3 | \\{n}.4 | \\bar \"|.\" }}\n"));
        }
        src.push_str(
            "\\score { << \\new Staff \\with { instrumentName = \"A\" } \\fa \\new Staff \\with { instrumentName = \"B\" } \\fb \
             \\new Staff \\with { instrumentName = \"C\" } \\fc \\new PianoStaff \\with { instrumentName = \"Piano\" } << \\new Staff \\pu \\new Staff \\pl >> >> \\layout {} \\midi {} }\n",
        );
        piece(&src)
    }

    #[test]
    fn off_shows_every_staff_and_does_not_look() {
        let p = score([["R1"; 4], ["c''1"; 4], ["R1"; 4], ["R1"; 4], ["R1"; 4]]);
        let v = Visibility::new(&p, HideEmpty::Off);
        assert_eq!(v.shown(0, 3, 1), vec![0, 1, 2, 3, 4]);
        assert!(!v.busy(0, 1));
    }

    #[test]
    fn marks_spans_and_tuplets_keep_a_staff() {
        let p = score([
            // A dynamic on a rest; a fermata on a whole-bar rest.
            ["r1\\p", "R1", "R1\\fermata", "R1"],
            // A hairpin from bar 1 over the rests of bar 2, ended by `\!` at bar 3's first moment:
            // it stops at the bar line, so bar 3 prints nothing.
            ["c''1\\<", "R1", "r1\\!", "R1"],
            // A tuplet of rests; a slur open through bar 3.
            ["\\tuplet 3/2 { r4 r4 r4 } r2", "c''1(", "r1", "c''1)"],
            // A spelled-out crescendo over the rests of bars 2 and 3, ended by a dynamic on a
            // rest in bar 3.
            ["c''1\\cresc", "R1", "r2 r2\\f", "R1"],
            ["c1\\sustainOn", "R1", "s1\\sustainOff", "R1"],
        ]);
        let v = Visibility::new(&p, HideEmpty::All);
        let row = |k: usize| (0..5).map(|s| v.busy(k, s)).collect::<Vec<_>>();
        assert_eq!(row(0), [true, true, true, true, true]);
        // Bar 2: the hairpin, the slur, the crescendo and the pedal are open; staff 0 rests.
        assert_eq!(row(1), [false, true, true, true, true]);
        assert_eq!(row(2), [true, false, true, true, true]);
        assert_eq!(row(3), [false, false, true, false, false]);
        // The piano's staves go together.
        assert_eq!(v.shown(1, 1, 1), vec![1, 2, 3, 4]);
        assert_eq!(v.shown(3, 3, 1), vec![2]);
    }

    /// A breath mark or caesura after a rest marks no break in the staff's sound: a bar of rests
    /// with one keeps no staff; after a note, the note keeps it.
    #[test]
    fn a_breath_after_a_rest_keeps_no_staff() {
        let p = score([["r2 \\breathe r2", "c''2 \\breathe r2", "r1 \\caesura", "R1"], ["c''1"; 4], ["R1"; 4], ["R1"; 4], ["R1"; 4]]);
        let v = Visibility::new(&p, HideEmpty::All);
        assert_eq!((0..4).map(|k| v.busy(k, 0)).collect::<Vec<_>>(), [false, true, false, false]);
    }

    /// Only what the drawing stages print keeps a staff: a slur never closed is not drawn, a
    /// tuplet of spacers prints nothing, a `\!` prints nothing of its own; a slur drawn to a rest
    /// and a hairpin ended after a measure's first moment reach into that measure.
    #[test]
    fn spans_keep_a_staff_only_where_they_are_drawn() {
        let p = score([
            // A slur never closed.
            ["c''1(", "R1", "R1", "R1"],
            // A tuplet of spacers.
            ["R1", "\\tuplet 3/2 { s4 s4 s4 } s2", "R1", "R1"],
            // A slur to a rest at bar 3's first moment.
            ["c''1(", "R1", "r1)", "R1"],
            // A hairpin ended by `\!` on the second half of bar 3; a stray `\!` in bar 4.
            ["c''1\\<", "R1", "r2 r2\\!", "r1\\!"],
            // A hairpin nothing ends: drawn to its own bar line only.
            ["c''1\\<", "R1", "R1", "R1"],
        ]);
        let v = Visibility::new(&p, HideEmpty::All);
        let row = |k: usize| (0..5).map(|s| v.busy(k, s)).collect::<Vec<_>>();
        assert_eq!(row(0), [true, false, true, true, true]);
        assert_eq!(row(1), [false, false, true, true, false]);
        assert_eq!(row(2), [false, false, true, true, false]);
        assert_eq!(row(3), [false, false, false, false, false]);
    }

    /// A hairpin of one `<< \\ >>` branch keeps its staff busy over the rests to its own end,
    /// whatever the other branch marks in between; the stream's next mark ends it.
    #[test]
    fn a_branch_hairpin_keeps_its_staff_to_its_end() {
        let p = score([
            ["<< { c''1\\< } \\\\ { a'1\\p } >>", "<< { R1 } \\\\ { r2 r2\\f } >>", "R1", "<< { r2 r2\\ff } \\\\ { R1 } >>"],
            ["<< { c''1\\< } \\\\ { a'1 } >>", "R1", "r2 r2\\f", "R1"],
            ["R1"; 4],
            ["R1"; 4],
            ["R1"; 4],
        ]);
        let v = Visibility::new(&p, HideEmpty::All);
        let staff = |s: usize| (0..4).map(|k| v.busy(k, s)).collect::<Vec<_>>();
        // Branch 1's crescendo ends at its own `\ff` in bar 4; branch 2's `\p` and `\f` do not
        // end it.
        assert_eq!(staff(0), [true, true, true, true]);
        // A branch's crescendo ended by the stream's `\f` after the `>>`.
        assert_eq!(staff(1), [true, true, true, false]);
    }

    #[test]
    fn the_first_system_and_an_empty_one_show_every_staff() {
        let p = score([["R1"; 4], ["c''1", "R1", "R1", "R1"], ["R1"; 4], ["R1"; 4], ["R1"; 4]]);
        let after = Visibility::new(&p, HideEmpty::AfterFirst);
        assert_eq!(after.shown(0, 1, 0), vec![0, 1, 2, 3, 4]);
        assert_eq!(after.shown(0, 1, 1), vec![1]);
        let all = Visibility::new(&p, HideEmpty::All);
        assert_eq!(all.shown(0, 1, 0), vec![1]);
        // Nothing plays: every staff.
        assert_eq!(all.shown(2, 3, 2), vec![0, 1, 2, 3, 4]);
        // A clef change on a resting staff does not count.
        let p = score([["R1"; 4], ["c''1"; 4], ["R1", "\\clef bass R1", "R1", "R1"], ["R1"; 4], ["R1"; 4]]);
        assert_eq!(Visibility::new(&p, HideEmpty::All).shown(1, 1, 1), vec![1]);
    }

    #[test]
    fn a_merged_staff_is_never_shown_and_shows_its_carrier() {
        let mut p = score([["R1"; 4], ["R1"; 4], ["c''1"; 4], ["R1"; 4], ["R1"; 4]]);
        p.staves[2].merged_into = Some(1);
        assert_eq!(Visibility::new(&p, HideEmpty::Off).shown(0, 3, 0), vec![0, 1, 3, 4]);
        assert_eq!(Visibility::new(&p, HideEmpty::All).shown(0, 3, 1), vec![1]);
    }

    #[test]
    fn names() {
        for h in HideEmpty::ALL {
            assert_eq!(HideEmpty::from_name(h.name()), Some(h));
        }
        assert_eq!(HideEmpty::default(), HideEmpty::Off);
        assert_eq!(HideEmpty::from_name("sometimes"), None);
    }
}
