//! Export mode: `\invertChords n music`, `\dropNote n music` and `\raiseNote n music`
//! ([`crate::voicing`]). The function stays in the model as `command:<name>` text in front of
//! its music (`{ \invertChords 1 music }`); the exporter moves the chord notes. `q` repeats
//! a chord as the functions leave it, so the last chord is kept voiced here.

use ariolos_lex::Kind;

use super::{ChordHead, Ctx, Fail, Octaves, Parser, RawPitch, R};
use crate::model::*;
use crate::voicing::Voicing;

/// Longest accepted number argument, in digits.
const MAX_DIGITS: usize = 6;

fn number(text: &str) -> Option<i64> {
    if text.is_empty() || text.len() > MAX_DIGITS || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

fn step_index(step: Step) -> i64 {
    match step {
        Step::C => 0,
        Step::D => 1,
        Step::E => 2,
        Step::F => 3,
        Step::G => 4,
        Step::A => 5,
        Step::B => 6,
    }
}

impl Parser<'_> {
    /// A voicing function and its number at the cursor (`1`, `-1` or `#1`), with the
    /// number of tokens they take.
    pub(super) fn voicing_head(&self) -> Option<(Voicing, usize)> {
        let t = self.cur()?;
        let name = t.text.strip_prefix('\\')?;
        if t.kind != Kind::Command || !Voicing::is_command(name) {
            return None;
        }
        let a = self.peek(1)?;
        let (n, used) = match a.kind {
            Kind::Number => (number(&a.text)?, 2),
            Kind::Direction if a.text == "-" => {
                let b = self.peek(2)?;
                if b.space || b.kind != Kind::Number {
                    return None;
                }
                (-number(&b.text)?, 3)
            }
            Kind::Scheme => {
                let body = a.text.strip_prefix('#')?;
                match body.strip_prefix('-') {
                    Some(digits) => (-number(digits)?, 2),
                    None => (number(body)?, 2),
                }
            }
            _ => return None,
        };
        // `1.` or `1*2` is a duration, not a number.
        if self
            .peek(used)
            .is_some_and(|x| !x.space && matches!(x.kind, Kind::Dot | Kind::Scale))
        {
            return None;
        }
        Some((Voicing::from_command(name, n)?, used))
    }

    /// The function and its music argument, as `{ \name n music }`.
    pub(super) fn voicing_music(&mut self, ctx: Ctx, v: Voicing, used: usize) -> R<Item> {
        let x = self.cur().map(|t| t.text.clone()).unwrap_or_default();
        if ctx == Ctx::Bar {
            return Err(Fail::Level3(format!("{x} inside a bar")));
        }
        let start = self.i;
        self.i += used;
        let lily = self.join(start);
        // Inside `\relative` LilyPond voices the written octaves before making them
        // relative; the exporter refuses that.
        if matches!(self.octaves, Some(Octaves::Relative(..))) {
            return Ok(Item::Verbatim(Verbatim {
                kind: "voicing_relative".to_string(),
                lily,
            }));
        }
        self.hoist_comments(ctx);
        self.voicing.push(v);
        let music = self.item(ctx);
        self.voicing.pop();
        let head = Item::Verbatim(Verbatim {
            kind: format!("command:{}", x.trim_start_matches('\\')),
            lily,
        });
        Ok(Item::Seq(Group {
            items: vec![head, music?],
        }))
    }

    /// A `q` chord: the functions do not move it again (it repeats the last chord as they
    /// left it), so inside one it follows a `voicing_reset` mark: `{ <mark> q }`.
    pub(super) fn unvoiced(&self, q: Item) -> Item {
        if self.voicing.is_empty() {
            return q;
        }
        let mark = Item::Verbatim(Verbatim {
            kind: "voicing_reset".to_string(),
            lily: String::new(),
        });
        Item::Seq(Group {
            items: vec![mark, q],
        })
    }

    /// A chord's notes as the voicing functions around it leave them (innermost first).
    /// Inside `\relative` the notes are already absolute, as LilyPond voices them.
    pub(super) fn voiced(&self, heads: Vec<ChordHead>) -> Vec<ChordHead> {
        if self.voicing.is_empty() {
            return heads;
        }
        let mut pitches: Vec<RawPitch> = Vec::with_capacity(heads.len());
        for h in &heads {
            match h {
                ChordHead::Pitch(p) => pitches.push(*p),
                ChordHead::Drum(_) => return heads,
            }
        }
        let mut keys: Vec<(i64, i64)> = pitches
            .iter()
            .map(|p| {
                let octave = p.octave.unwrap_or(3);
                (octave * 7 + step_index(p.step), i64::from(p.alter.halves()))
            })
            .collect();
        let mut total = vec![0i64; keys.len()];
        for v in self.voicing.iter().rev() {
            let shifts = v.shifts(&keys);
            for ((k, t), s) in keys.iter_mut().zip(total.iter_mut()).zip(shifts) {
                k.0 += 7 * s;
                *t += s;
            }
        }
        pitches
            .into_iter()
            .zip(total)
            .map(|(mut p, s)| {
                if s != 0 {
                    p.octave = Some(p.octave.unwrap_or(3) + s);
                }
                ChordHead::Pitch(p)
            })
            .collect()
    }
}
