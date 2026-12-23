//! Lyrics and lyric words. Chord symbols are not imported.
//! A lyric's explicit name, or number without a name, becomes a stanza label at its first
//! word and when it changes. Elisions join text groups on one note; formatting runs do not.

use std::collections::BTreeMap;

use ariolos_score::model::{
    Item, Lyrics, Post, Syllable, SyllableLily, SyllableSkip, SyllableText, Top, TopAssign, True,
};
use ariolos_score::printer::quote;

use super::Builder;
use crate::tables::NUM_WORDS;
use crate::text::int_or;
use crate::types::{EvId, EvKind};
use crate::unicode::{decimal_value, is_alnum};

impl<'d> Builder<'d> {
    /// `lyrics`: one `\lyricmode` variable per verse of each stream.
    pub fn lyrics(&mut self) -> Vec<Top> {
        let mut out = Vec::new();
        for st in 0..self.streams.len() {
            if self.streams[st].drum {
                continue;
            }
            let notes: Vec<EvId> = self.streams[st]
                .events
                .iter()
                .copied()
                .filter(|&e| self.ev(st, e).kind == EvKind::Note)
                .collect();
            let mut order = BTreeMap::new();
            for (note, &e) in notes.iter().enumerate() {
                for (verse, lyric) in &self.ev(st, e).lyrics {
                    order
                        .entry(verse.clone())
                        .or_insert_with(|| match lyric.name_order {
                            Some(at) => (true, 0, note, at),
                            None => (false, int_or(Some(verse), 99), 0, 0),
                        });
                }
            }
            let mut verses: Vec<String> = order.keys().cloned().collect();
            verses.sort_by_cached_key(|v| (order[v], v.clone()));
            if verses.is_empty() {
                continue;
            }
            // a syllable under a slurred or tied note is a melisma unless the verse ignores them
            let mut busy = Vec::with_capacity(notes.len());
            let mut slur_open: i64 = 0;
            let mut tied_prev = false;
            for &e in &notes {
                let ev = self.ev(st, e);
                busy.push(slur_open > 0 || tied_prev);
                for p in &ev.post {
                    if let Post::Slur { value, .. } = p {
                        slur_open += if value.text() == "(" { 1 } else { -1 };
                    }
                }
                slur_open = slur_open.max(0);
                tied_prev = ev.heads.iter().any(|h| h.tie_start);
            }
            for (vi, verse) in verses.iter().take(8).enumerate() {
                let ignore = busy
                    .iter()
                    .zip(&notes)
                    .any(|(&b, &e)| b && self.ev(st, e).lyrics.contains_key(verse));
                let mut items: Vec<Syllable> = Vec::new();
                if ignore {
                    items.push(Syllable::Lily(SyllableLily {
                        lily: "\\set ignoreMelismata = ##t".to_string(),
                    }));
                }
                let mut stanza = None;
                for (&b, &e) in busy.iter().zip(&notes) {
                    if let Some(l) = self.ev(st, e).lyrics.get(verse) {
                        // An elision must have text on both sides. Empty components of
                        // imported elisions or literal tildes cannot be written in strict
                        // notation; keep their words and report the simplification.
                        let parts: Vec<&str> = l.texts.iter().flat_map(|t| t.split('~')).collect();
                        let malformed =
                            parts.len() > 1 && parts.iter().any(|t| t.trim().is_empty());
                        let words: Vec<&str> = parts
                            .into_iter()
                            .map(str::trim)
                            .filter(|t| !t.is_empty())
                            .collect();
                        let (syllabic, extend) = (l.syllabic.clone(), l.extend);
                        let label = l.stanza.clone();
                        let text = lyric_syllable(&words);
                        let has_words = !words.is_empty();
                        if malformed {
                            let bar = self.bar(self.ev(st, e).measure);
                            self.report.add("other", bar, Some("lyric"));
                        }
                        // Labels are context settings, not syllables: print one at the
                        // first sung word and when its explicit value changes. An empty
                        // lyric must not leave a dangling stanza setter.
                        if let Some(label) =
                            label.filter(|s| has_words && stanza.as_ref() != Some(s))
                        {
                            items.push(Syllable::Lily(SyllableLily {
                                lily: format!("\\set stanza = {}", quote(&label)),
                            }));
                            stanza = Some(label);
                        }
                        items.push(Syllable::Text(SyllableText {
                            text,
                            dur: None,
                            hyphen: matches!(syllabic.as_str(), "begin" | "middle").then_some(True),
                            extender: extend.then_some(True),
                        }));
                    } else if ignore || !b {
                        items.push(Syllable::Skip(SyllableSkip { skip: True }));
                    }
                }
                while matches!(items.last(), Some(Syllable::Skip(_))) {
                    items.pop();
                }
                if let Some(Syllable::Text(t)) = items.last_mut() {
                    t.hyphen = None; // a hyphen needs a following syllable
                }
                if !items.iter().any(|x| matches!(x, Syllable::Text(_))) {
                    continue;
                }
                let wanted = format!(
                    "{}Verse{}",
                    self.streams[st].name,
                    NUM_WORDS[(vi + 1).min(16)]
                );
                let name = self.unique(&wanted);
                // The assembly sorts these numeric line positions. Keeping the original
                // name as key would alphabetize unnumbered verses a second time.
                self.streams[st]
                    .lyrics
                    .insert((vi + 1).to_string(), name.clone());
                out.push(Top::Assign(TopAssign {
                    name,
                    value: Item::Lyrics(Lyrics {
                        keyword: None,
                        items,
                    }),
                }));
            }
            if verses.len() > 8 {
                self.report.add("lyrics_verses", None, None);
            }
        }
        out
    }
}

/// Quote an elided syllable as a whole when any part needs quotes. Quoting each part
/// separately (`"two words"~a`) would split it into several lexer tokens and sung notes.
fn lyric_syllable(parts: &[&str]) -> String {
    let joined = parts.join("~");
    if !parts.is_empty() && parts.iter().all(|part| lyric_word(part) == *part) {
        joined
    } else {
        quote(&joined)
    }
}

/// `[^\W\d_]` of the plain-word pattern: a word character that is no digit and no underscore.
fn is_letter(c: char) -> bool {
    is_alnum(c) && decimal_value(c).is_none() && c != '_'
}

/// Plain words stay, anything else is quoted.
///
/// A plain word is `L(?:L|P(?=L))*E*`: a letter, letters with single inner punctuation
/// (`P` = `'’.,;:!?-`), then trailing punctuation (`E` = `.,;:!?'’`). The group always ends
/// on a letter, which `E` cannot take back, so the greedy match decides.
pub fn lyric_word(t: &str) -> String {
    let chars: Vec<char> = t.chars().collect();
    let plain = match chars.first() {
        Some(&c) if is_letter(c) => {
            let mut i = 1;
            loop {
                match chars.get(i) {
                    Some(&c) if is_letter(c) => i += 1,
                    Some(&c)
                        if "'\u{2019}.,;:!?-".contains(c)
                            && chars.get(i + 1).is_some_and(|&n| is_letter(n)) =>
                    {
                        i += 1
                    }
                    _ => break,
                }
            }
            chars[i..].iter().all(|&c| ".,;:!?'\u{2019}".contains(c))
        }
        _ => false,
    };
    if plain {
        t.to_string()
    } else {
        quote(t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lyric_words_plain_or_quoted() {
        for plain in [
            "love", "don't", "o'", "a-b", "end.", "end...", "ça", "word’s", "a.b.", "it's!", "a!b",
            "Ⅻ", "a²",
        ] {
            assert_eq!(lyric_word(plain), plain);
        }
        for quoted in ["a--b", "x2", "2x", "_a", "a b", "", "ab-", "-ab"] {
            assert_eq!(lyric_word(quoted), quote(quoted));
        }
    }
}
