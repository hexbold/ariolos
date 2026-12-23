//! Performance words in text directions and `\tempo` texts: `cresc.`, `dim.`, `subito`, `rit.`,
//! `accel.`, `a tempo`, `Tempo I`. Matching is by whole words, so `sempre cresc.` and
//! `poco a poco cresc.` count and `ritmico` does not.

/// Lower-case words of a text (letters and digits; `più` reads as `piu`).
pub fn tokens(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for c in text.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'à' | 'á' => 'a',
            'è' | 'é' => 'e',
            'ì' | 'í' => 'i',
            'ò' | 'ó' => 'o',
            'ù' | 'ú' => 'u',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            cur.push(c);
        } else if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// A dynamic word: crescendo, diminuendo or subito.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynWord {
    Cresc,
    Dim,
    Subito,
}

pub fn dynamic_word(words: &[String]) -> Option<DynWord> {
    let mut subito = false;
    for w in words {
        if w.starts_with("cresc") {
            return Some(DynWord::Cresc);
        }
        if w.starts_with("dim")
            || w.starts_with("decresc")
            || w.starts_with("smorz")
            || matches!(w.as_str(), "calando" | "morendo" | "perdendosi")
        {
            return Some(DynWord::Dim);
        }
        subito |= matches!(w.as_str(), "sub" | "subito");
    }
    subito.then_some(DynWord::Subito)
}

/// A tempo word.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TempoWord {
    /// A gradual change to this fraction of the tempo (below 1 slower).
    Gradual(f64),
    /// Back to the tempo written before the change.
    ATempo,
    /// Back to the first tempo of the piece.
    Primo,
}

/// The tempo word among `words`: rit. ends at 3/4 of the tempo, calando and the like at 0.85,
/// accel. at 1.2; `poco` halves the change, `molto` makes it half again as large.
pub fn tempo_word(words: &[String]) -> Option<TempoWord> {
    let at = |i: usize| words.get(i).map(String::as_str);
    let mut base = None;
    for (i, w) in words.iter().enumerate() {
        match w.as_str() {
            "tempo" if i > 0 && at(i - 1) == Some("a") => return Some(TempoWord::ATempo),
            "tempo" if matches!(at(i + 1), Some("i" | "1" | "primo")) => {
                return Some(TempoWord::Primo)
            }
            "rit" | "ritard" | "ritardando" | "riten" | "ritenuto" | "ritenente" | "rall"
            | "rallent" | "rallentando" | "allarg" | "allargando" | "slentando" | "slent" => {
                base = base.or(Some(0.75))
            }
            "calando" | "morendo" | "smorz" | "smorzando" | "perdendosi" => {
                base = base.or(Some(0.85))
            }
            // Not `string`: it names string instruments as often as it abbreviates stringendo.
            "accel" | "accelerando" | "stringendo" | "affrettando" | "stretto" => {
                base = base.or(Some(1.2))
            }
            _ => {}
        }
    }
    let f: f64 = base?;
    // `poco a poco` describes the gradual change itself, not its size.
    let poco = words
        .iter()
        .enumerate()
        .any(|(i, w)| w == "poco" && at(i + 1) != Some("a") && (i < 2 || at(i - 1) != Some("a")));
    let molto = words.iter().any(|w| w == "molto");
    let power = if molto {
        1.5
    } else if poco {
        0.5
    } else {
        1.0
    };
    Some(TempoWord::Gradual(f.powf(power)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dw(s: &str) -> Option<DynWord> {
        dynamic_word(&tokens(s))
    }

    fn tw(s: &str) -> Option<TempoWord> {
        tempo_word(&tokens(s))
    }

    #[test]
    fn dynamic_words() {
        assert_eq!(dw("cresc."), Some(DynWord::Cresc));
        assert_eq!(dw("sempre cresc."), Some(DynWord::Cresc));
        assert_eq!(dw("poco a poco cresc."), Some(DynWord::Cresc));
        assert_eq!(dw("decresc."), Some(DynWord::Dim));
        assert_eq!(dw("smorzando"), Some(DynWord::Dim));
        assert_eq!(dw("subito"), Some(DynWord::Subito));
        assert_eq!(dw("sub. p"), Some(DynWord::Subito));
        assert_eq!(dw("dolce"), None);
    }

    #[test]
    fn tempo_words() {
        assert_eq!(tw("rit."), Some(TempoWord::Gradual(0.75)));
        assert_eq!(tw("poco rall."), Some(TempoWord::Gradual(0.75f64.sqrt())));
        assert_eq!(
            tw("molto rit."),
            Some(TempoWord::Gradual(0.75f64.powf(1.5)))
        );
        assert_eq!(tw("poco a poco accel."), Some(TempoWord::Gradual(1.2)));
        assert_eq!(tw("a tempo"), Some(TempoWord::ATempo));
        assert_eq!(tw("Tempo I"), Some(TempoWord::Primo));
        assert_eq!(tw("Tempo I (Scherzo)"), Some(TempoWord::Primo));
        assert_eq!(tw("Più mosso"), None);
        assert_eq!(tw("ritmico"), None);
        assert_eq!(tw("Strings"), None);
        assert_eq!(tw("string ensemble 1"), None);
        assert_eq!(
            tw("poco ritard. "),
            Some(TempoWord::Gradual(0.75f64.sqrt()))
        );
        assert_eq!(tw("senza tempo"), None);
        assert_eq!(tw("Allegro"), None);
    }
}
