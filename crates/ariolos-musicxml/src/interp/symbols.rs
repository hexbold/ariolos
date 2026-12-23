//! ChordNames and FiguredBass contexts, and chord or figure mode music the model keeps as
//! text. Their music is walked for its timing like any other (repeats, partials, tuplets);
//! chords become chord symbols, rests "N.C." and figure groups figured bass. They create no
//! part: a chord name line belongs to the staff below it, a figure line to the staff above
//! it (or to the staff it is written in), resolved once every staff exists.

use super::*;
use crate::figures::Figure;
use crate::harmony::{ChordSpec, Harmony};

/// Where a line of symbols is printed.
#[derive(Debug, Clone, Copy)]
pub(super) enum Target {
    Staff(StaffId),
    /// The first staff created after this many staves (else the last one before).
    Next(usize),
    /// The last staff created before this many staves (else the next one).
    Previous(usize),
}

pub(super) struct Line {
    figures: bool,
    target: Target,
    /// `chordChanges`: a chord equal to the previous one does not print.
    changes: bool,
    /// `useBassFigureExtenders`.
    extenders: bool,
    /// `figuredBassAlterationDirection` / `figuredBassPlusDirection` set to the right.
    alter_right: bool,
    plus_right: bool,
    last: Option<Harmony>,
    harmonies: Vec<(Q, Harmony, bool, usize)>,
    /// Onset, length, figures, extenders on, sequence number.
    groups: Vec<(Q, Q, Vec<Figure>, bool, usize)>,
}

fn flag(value: &str) -> bool {
    value.contains("##t")
}

/// A direction value is `#RIGHT` (or `#1`); LEFT, CENTER and other values keep the default.
fn right(value: &str) -> bool {
    let v = value.rsplit('=').next().unwrap_or(value).trim();
    matches!(v, "#RIGHT" | "#1")
}

impl<'a> Walker<'a> {
    fn new_line(&mut self, figures: bool, target: Target, with: &[BlockItem]) -> usize {
        let mut line = Line {
            figures,
            target,
            changes: false,
            extenders: false,
            alter_right: false,
            plus_right: false,
            last: None,
            harmonies: Vec::new(),
            groups: Vec::new(),
        };
        for it in with {
            if let BlockItem::Assign(a) = it {
                match a.name.as_str() {
                    "chordChanges" => line.changes = flag(&a.value),
                    "useBassFigureExtenders" => line.extenders = flag(&a.value),
                    "figuredBassAlterationDirection" => line.alter_right = right(&a.value),
                    "figuredBassPlusDirection" => line.plus_right = right(&a.value),
                    _ => {}
                }
            }
        }
        self.lines.push(line);
        self.lines.len() - 1
    }

    fn default_target(&self, figures: bool, ctx: &Ctx) -> Target {
        let n = self.tl.staves.len();
        match ctx.staff {
            Some(s) => Target::Staff(s),
            None if figures => Target::Previous(n),
            None => Target::Next(n),
        }
    }

    /// `\new ChordNames` / `\new FiguredBass`.
    pub(super) fn symbol_context(&mut self, c: &'a Context, ctx: &mut Ctx, t: Q) -> R<Q> {
        let figures = c.context == "FiguredBass";
        let target = self.default_target(figures, ctx);
        let line = self.new_line(figures, target, c.with.as_deref().unwrap_or(&[]));
        let mut c2 = ctx.clone();
        c2.symbols = Some(line);
        c2.voice = None;
        c2.multi = None;
        self.walk(&c.music, &mut c2, t)
    }

    /// Chord or figure mode music kept as text: symbols in a ChordNames or FiguredBass line
    /// (`\chords` and `\figures` make their own), notes elsewhere.
    pub(super) fn mode_verbatim(
        &mut self,
        v: &'a ariolos_score::model::Verbatim,
        ctx: &mut Ctx,
        t: Q,
    ) -> R<Q> {
        let Some(m) = self.modes.and_then(|m| m.get(v)) else {
            return Err(ExportError::unsupported(
                "unreadable chord or figure mode music",
            ));
        };
        let Some(music) = m.music() else {
            return Ok(t);
        };
        let mut c2 = ctx.clone();
        let line_kind = ctx.symbols.map(|l| self.lines[l].figures);
        match line_kind {
            Some(f) if f == m.figure => {}
            // Figures in a chord name line or the reverse print nothing.
            Some(_) => return Ok(t),
            None if m.figure || m.own_context => {
                let target = self.default_target(m.figure, ctx);
                let line = self.new_line(m.figure, target, &[]);
                c2.symbols = Some(line);
                c2.voice = None;
                c2.multi = None;
            }
            None => c2.mode_notes = true,
        }
        let end = self.walk(music, &mut c2, t)?;
        if c2.symbols.is_none() {
            self.adopt(ctx, &c2);
        }
        Ok(end)
    }

    fn sym_len(&self, ctx: &Ctx, d: &Duration) -> R<Q> {
        if ctx.grace.is_some() {
            return Ok(Q::ZERO);
        }
        dur_len(d)?.mul(ctx.scale)
    }

    /// A chord symbol, or "N.C." for `None`; `chordChanges` skips a repeated "N.C." too.
    fn push_harmony(&mut self, line: usize, at: Q, h: Option<Harmony>) {
        let seq = self.next_seq();
        let l = &mut self.lines[line];
        let h = h.unwrap_or_else(Harmony::no_chord);
        let print = !(l.changes && l.last.as_ref() == Some(&h));
        l.last = Some(h.clone());
        l.harmonies.push((at, h, print, seq));
    }

    fn harmony_of(&self, spec: &ChordSpec, ctx: &Ctx) -> R<Harmony> {
        let h = Harmony::of(spec);
        match ctx.transpose {
            Some(iv) => h
                .transposed(iv)
                .ok_or_else(|| ExportError::unsupported("transposed chord out of range")),
            None => Ok(h),
        }
    }

    /// An item inside a symbol line, or `None` for music walked as usual (sequences,
    /// repeats, tuplets, partials, time signatures, bar lines, references).
    pub(super) fn symbol_item(&mut self, item: &'a Item, ctx: &mut Ctx, t: Q) -> R<Option<Q>> {
        let Some(line) = ctx.symbols else {
            return Ok(None);
        };
        let figures = self.lines[line].figures;
        let end = match item {
            Item::Chord(c) => {
                let len = self.sym_len(ctx, &c.dur)?;
                if !figures && len > Q::ZERO {
                    let spec = match self.modes.and_then(|m| m.chords.get(&addr(c))) {
                        Some(s) => Some(s.clone()),
                        None => {
                            let ps: Vec<SPitch> = c
                                .notes
                                .iter()
                                .filter_map(|n| n.pitch.as_ref())
                                .map(spitch)
                                .collect();
                            ChordSpec::from_pitches(&ps)
                        }
                    };
                    if let Some(spec) = spec {
                        let h = self.harmony_of(&spec, ctx)?;
                        self.push_harmony(line, t, Some(h));
                    }
                }
                t.add(len)?
            }
            Item::Note(n) => {
                let len = self.sym_len(ctx, &n.dur)?;
                if figures {
                    if let Some(f) = self.modes.and_then(|m| m.figures.get(&addr(n))) {
                        let seq = self.next_seq();
                        let l = &mut self.lines[line];
                        let mut f = f.clone();
                        for x in &mut f {
                            x.alter_after = l.alter_right;
                            x.plus_after = l.plus_right;
                        }
                        l.groups.push((t, len, f, l.extenders, seq));
                    }
                } else if let (Some(p), true) = (&n.pitch, len > Q::ZERO) {
                    let spec = ChordSpec::from_pitches(&[spitch(p)]);
                    if let Some(spec) = spec {
                        let h = self.harmony_of(&spec, ctx)?;
                        self.push_harmony(line, t, Some(h));
                    }
                }
                t.add(len)?
            }
            Item::Rest(r) => {
                let len = self.sym_len(ctx, &r.dur)?;
                if !figures && len > Q::ZERO {
                    self.push_harmony(line, t, None);
                }
                t.add(len)?
            }
            // A multi-measure rest prints "N.C." like a rest (LilyPond 2.26).
            Item::Mrest(s) => {
                let len = self.sym_len(ctx, &s.dur)?;
                if !figures && len > Q::ZERO {
                    self.push_harmony(line, t, None);
                }
                t.add(len)?
            }
            Item::Skip(s) => t.add(self.sym_len(ctx, &s.dur)?)?,
            // Timing is the score's; the line has no part of its own to note it in.
            Item::Time(tm) => {
                if let Some(seq) = self.time(&tm.value, ctx, t)? {
                    self.note_src(seq, addr(tm));
                }
                t
            }
            Item::Verbatim(v) if v.kind.starts_with("set:") || v.kind.starts_with("unset") => {
                let set = !v.lily.contains("\\unset");
                let on = set && flag(&v.lily);
                let to_right = set && right(&v.lily);
                let l = &mut self.lines[line];
                match v.kind.trim_start_matches("set:") {
                    "chordChanges" => l.changes = on,
                    "useBassFigureExtenders" => l.extenders = on,
                    "figuredBassAlterationDirection" => l.alter_right = to_right,
                    "figuredBassPlusDirection" => l.plus_right = to_right,
                    _ => {}
                }
                t
            }
            Item::Command(c) => {
                match c.name.as_str() {
                    "bassFigureExtendersOn" => self.lines[line].extenders = true,
                    "bassFigureExtendersOff" => self.lines[line].extenders = false,
                    "break"
                    | "pageBreak"
                    | "section"
                    | "fine"
                    | "numericTimeSignature"
                    | "defaultTimeSignature" => return Ok(None),
                    _ => {}
                }
                t
            }
            Item::Verbatim(v) if v.kind == "chord" || v.kind == "figure" => return Ok(None),
            Item::Verbatim(v) if v.kind.starts_with("command:") => return Ok(None),
            Item::Clef(_)
            | Item::Key(_)
            | Item::Transposition(_)
            | Item::Ottava(_)
            | Item::Change(_)
            | Item::Grace(_)
            | Item::AfterGrace(_)
            | Item::Lyrics(_)
            | Item::Lyricsto(_)
            | Item::Addlyrics(_)
            | Item::VoiceSep(_)
            | Item::Verbatim(_) => t,
            _ => return Ok(None),
        };
        Ok(Some(end))
    }

    fn resolve(&self, target: Target) -> Option<StaffId> {
        let n = self.tl.staves.len();
        match target {
            Target::Staff(s) => Some(s),
            Target::Next(k) if k < n => Some(k),
            Target::Next(k) => k.checked_sub(1).filter(|s| *s < n),
            Target::Previous(k) => k.checked_sub(1).or((k < n).then_some(k)),
        }
    }

    /// Places every line's symbols on its staff, with extender lines between figure groups.
    pub(super) fn finish_symbols(&mut self) {
        for line in std::mem::take(&mut self.lines) {
            let Some(staff) = self.resolve(line.target) else {
                continue;
            };
            for (at, harmony, print, seq) in line.harmonies {
                self.tl.harmonies.push(HarmonyEv {
                    at,
                    staff,
                    harmony,
                    print,
                    seq,
                });
            }
            let mut groups = line.groups;
            groups.sort_by(|a, b| a.0.cmp(&b.0).then(a.4.cmp(&b.4)));
            for k in 1..groups.len() {
                let (head, tail) = groups.split_at_mut(k);
                let prev = &mut head[k - 1];
                let next = &mut tail[0];
                let joined = prev.0.add(prev.1).is_ok_and(|e| e == next.0);
                if next.3 && joined {
                    crate::figures::link(&mut prev.2, &mut next.2);
                }
            }
            for (at, dur, figures, _, seq) in groups {
                self.tl.figures.push(FigureEv {
                    at,
                    dur,
                    staff,
                    figures,
                    seq,
                });
            }
        }
    }
}
