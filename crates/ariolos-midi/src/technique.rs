//! Playing technique words of bowed strings: `pizz.` (also `pizzicato`) and `arco`. A word
//! belongs to the voice that carries it and holds from its moment until the next word of that
//! voice; a voice starts with the technique last written in its part before its first event
//! (a divisi voice that splits off keeps bowing while the other plays pizz., and the reverse).
//! A word on the part, or in a voice without notes (a line of directions), holds for all
//! voices of the part. Strings play arco until a word says otherwise.

use std::collections::HashMap;

use ariolos_musicxml::q::Q;
use ariolos_musicxml::timeline::{Anchor, DirEv, DirKind, DynPart, EvKind, Timeline, VoiceId};

use crate::words;

/// General MIDI pizzicato strings (0-based).
pub const PIZZICATO: u8 = 45;

/// General MIDI programs (0-based) of bowed strings: violin, viola, cello, contrabass,
/// tremolo strings, the string ensembles and the fiddle.
pub fn bowed(program: u8) -> bool {
    matches!(program, 40..=44 | 48 | 49 | 110)
}

/// `Some(true)` for pizz., `Some(false)` for arco; a text naming both says neither.
fn word(d: &DirEv) -> Option<bool> {
    let text: String = match &d.kind {
        DirKind::Words(runs) => runs.iter().map(|r| format!("{} ", r.text)).collect(),
        DirKind::DynamicText { parts, .. } => parts
            .iter()
            .filter_map(|p| match p {
                DynPart::Words(r) => Some(format!("{} ", r.text)),
                DynPart::Dynamic(_) => None,
            })
            .collect(),
        _ => return None,
    };
    let tokens = words::tokens(&text);
    let pizz = tokens.iter().any(|w| w.starts_with("pizz"));
    let arco = tokens.iter().any(|w| w == "arco");
    (pizz != arco).then_some(pizz)
}

/// Technique words per voice: (moment, order, pizz.), sorted.
pub struct Technique {
    voices: HashMap<VoiceId, Vec<(Q, usize, bool)>>,
}

impl Technique {
    pub fn new(tl: &Timeline) -> Technique {
        let mut order = 0usize;
        // Own words per voice, and per part the words of its voices and those on the part.
        let mut own: HashMap<VoiceId, Vec<(Q, usize, bool)>> = HashMap::new();
        let mut of_part: HashMap<usize, Vec<(Q, usize, bool)>> = HashMap::new();
        let mut on_part: HashMap<usize, Vec<(Q, usize, bool)>> = HashMap::new();
        for (v, voice) in tl.voices.iter().enumerate() {
            let notes = voice
                .events
                .iter()
                .any(|e| matches!(e.kind, EvKind::Note(_)));
            for e in &voice.events {
                let before = e.dirs.iter().map(|d| (e.onset, d));
                let end = e.onset.add(e.dur).unwrap_or(e.onset);
                let after = e.dirs_after.iter().map(|d| (end, d));
                for (at, d) in before.chain(after) {
                    let Some(p) = word(d) else { continue };
                    order += 1;
                    if notes {
                        own.entry(v).or_default().push((at, order, p));
                        of_part.entry(voice.part).or_default().push((at, order, p));
                    } else {
                        on_part.entry(voice.part).or_default().push((at, order, p));
                    }
                }
            }
        }
        for (p, part) in tl.parts.iter().enumerate() {
            let mut dirs: Vec<_> = part.dirs.iter().collect();
            dirs.sort_by_key(|d| d.seq);
            for d in dirs {
                let Some(w) = word(&d.dir) else { continue };
                let Anchor::Time { voice, at, .. } = d.anchor;
                order += 1;
                match voice {
                    Some(v) => {
                        own.entry(v).or_default().push((at, order, w));
                        of_part.entry(p).or_default().push((at, order, w));
                    }
                    None => on_part.entry(p).or_default().push((at, order, w)),
                }
            }
        }
        let mut voices = HashMap::new();
        for (v, voice) in tl.voices.iter().enumerate() {
            let start = voice.events.iter().map(|e| e.onset).min();
            let mut list: Vec<(Q, usize, bool)> = own.remove(&v).unwrap_or_default();
            list.extend(on_part.get(&voice.part).into_iter().flatten().copied());
            if let Some(start) = start {
                // The part's last word before the voice begins.
                let inherited = of_part
                    .get(&voice.part)
                    .into_iter()
                    .chain(on_part.get(&voice.part))
                    .flatten()
                    .filter(|w| w.0 < start)
                    .max_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
                // Before the voice's own words at that moment.
                if let Some(&(_, _, p)) = inherited {
                    list.push((start, 0, p));
                }
            }
            if !list.is_empty() {
                list.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
                voices.insert(v, list);
            }
        }
        Technique { voices }
    }

    /// Does voice `v` play pizz. at score moment `t`?
    pub fn pizz(&self, v: VoiceId, t: Q) -> bool {
        self.voices.get(&v).is_some_and(|list| {
            let k = list.partition_point(|w| w.0 <= t);
            k > 0 && list[k - 1].2
        })
    }

    /// Does any voice of the part ever play pizz.?
    pub fn any_pizz(&self, tl: &Timeline, part: usize) -> bool {
        self.voices
            .iter()
            .any(|(v, list)| tl.voices[*v].part == part && list.iter().any(|w| w.2))
    }
}
