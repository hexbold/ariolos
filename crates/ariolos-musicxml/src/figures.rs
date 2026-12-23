//! Figured bass: the figure groups of `\figuremode` (`<6 4+>`, `<_+>`, `<5/>`, `<6\\>`,
//! `<4\+>`) as MusicXML `<figured-bass>`, with extender lines where LilyPond draws them.

use ariolos_lex::{Kind, Token};

use crate::xml::El;

/// One figure of a group, top to bottom as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Figure {
    /// `None` for `_` (an accidental or nothing alone).
    pub number: Option<u32>,
    /// Accidental in semitones (0 natural).
    pub alter: Option<i8>,
    /// `\+`: augmented (a plus sign).
    pub plus: bool,
    /// `/`: diminished (slashed digit).
    pub slash: bool,
    /// `\\`: raised (back-slashed digit).
    pub backslash: bool,
    /// `\!`: never continued by an extender.
    pub no_continuation: bool,
    /// MusicXML extender type, set when extenders are on.
    pub extend: Option<&'static str>,
    /// `figuredBassAlterationDirection` and `figuredBassPlusDirection` set to `#RIGHT`: the
    /// accidental or the plus prints after the number.
    pub alter_after: bool,
    pub plus_after: bool,
}

impl Figure {
    fn blank() -> Figure {
        Figure {
            number: None,
            alter: None,
            plus: false,
            slash: false,
            backslash: false,
            no_continuation: false,
            extend: None,
            alter_after: false,
            plus_after: false,
        }
    }

    /// The same printed figure (what an extender may continue).
    pub fn same(&self, o: &Figure) -> bool {
        self.number == o.number
            && self.alter == o.alter
            && self.plus == o.plus
            && self.slash == o.slash
            && self.backslash == o.backslash
    }

    /// A continued figure prints nothing but its extender line.
    fn continued(&self) -> bool {
        matches!(self.extend, Some("continue" | "stop"))
    }
}

/// The figures of one group: the tokens between `<` and `>`. `None` for what LilyPond's
/// grammar refuses (an accidental or modifier before any figure, a stray token) and for
/// markup, string or Scheme figures, which are not read. Brackets (`[6 4]`) are not
/// written: MusicXML 3.0 has only parentheses around a whole group (per-figure brackets are
/// `<level>` in 3.1, spans its `type` in 4.0).
pub fn parse_group(tokens: &[Token]) -> Option<Vec<Figure>> {
    let mut out: Vec<Figure> = Vec::new();
    // Sharps and flats of the glued run of `+` and `-` the last sign belongs to.
    let mut run: Option<(i8, i8)> = None;
    for t in tokens {
        let in_run = run.take().filter(|_| !t.space);
        match (t.kind, t.text.as_str()) {
            (Kind::Number, digits) if digits.bytes().all(|b| b.is_ascii_digit()) => {
                let mut f = Figure::blank();
                f.number = digits.parse().ok().filter(|n| *n <= 99);
                out.push(f);
            }
            // `_`: a figure without a number.
            (Kind::Sign, "_") => out.push(Figure::blank()),
            (Kind::Sign, sign @ ("+" | "-")) => {
                let f = out.last_mut()?;
                let (mut sharp, mut flat) = in_run.unwrap_or((0, 0));
                if sign == "+" {
                    sharp = sharp.saturating_add(1);
                } else {
                    flat = flat.saturating_add(1);
                }
                f.alter = Some((sharp - flat).clamp(-2, 2));
                run = Some((sharp, flat));
            }
            (Kind::Sign, "!") => out.last_mut()?.alter = Some(0),
            (Kind::Sign, modifier) => {
                let f = out.last_mut()?;
                match modifier {
                    "\\+" => f.plus = true,
                    "\\!" => f.no_continuation = true,
                    "\\\\" => f.backslash = true,
                    "/" => f.slash = true,
                    _ => return None,
                }
            }
            (Kind::Bracket | Kind::LineComment | Kind::BlockComment, _) => {}
            _ => return None,
        }
    }
    Some(out)
}

/// Extender lines between consecutive groups (`prev` ends where `next` starts): a figure
/// equal to the one at the same place in the previous group continues its line.
pub fn link(prev: &mut [Figure], next: &mut [Figure]) {
    for (a, b) in prev.iter_mut().zip(next.iter_mut()) {
        if b.no_continuation || !a.same(b) {
            continue;
        }
        a.extend = Some(match a.extend {
            Some("stop" | "continue") => "continue",
            _ => "start",
        });
        b.extend = Some("stop");
    }
}

fn accidental(alter: i8) -> &'static str {
    match alter {
        2 => "double-sharp",
        1 => "sharp",
        0 => "natural",
        -1 => "flat",
        _ => "flat-flat",
    }
}

fn figure_el(f: &Figure) -> El {
    let mut el = El::new("figure");
    if !f.continued() {
        // Accidentals and the plus print before the number unless set to the right
        // (LilyPond's default directions are left). MusicXML has one prefix and one suffix:
        // a stroke through the digit comes first, then the signs in this order.
        let acc = f.alter.map(accidental);
        let plus = f.plus.then_some("plus");
        let stroke = if f.slash {
            Some("slash")
        } else if f.backslash {
            Some("back-slash")
        } else {
            None
        };
        let left = [
            acc.filter(|_| !f.alter_after),
            plus.filter(|_| !f.plus_after),
        ];
        let mut left = left.into_iter().flatten();
        let prefix = left.next();
        let right = [
            stroke,
            acc.filter(|_| f.alter_after),
            plus.filter(|_| f.plus_after),
        ];
        let suffix = right.into_iter().flatten().chain(left).next();
        if let Some(p) = prefix {
            el.push(El::text("prefix", p));
        }
        if let Some(n) = f.number {
            el.push(El::text("figure-number", n.to_string()));
        }
        if let Some(s) = suffix {
            el.push(El::text("suffix", s));
        }
    }
    if let Some(ty) = f.extend {
        el.push(El::new("extend").attr("type", ty));
    }
    el
}

/// A `<figured-bass>`; `duration` in divisions, already written. An empty group is an
/// unprinted placeholder that moves the next group to its moment under a held note.
pub fn element(figures: &[Figure], duration: Option<String>) -> El {
    let mut el = El::new("figured-bass");
    if figures.is_empty() {
        el.set_attr("print-object", "no");
        el.push(El::new("figure"));
    }
    for f in figures {
        el.push(figure_el(f));
    }
    if let Some(d) = duration {
        el.push(El::text("duration", d));
    }
    el
}

#[cfg(test)]
mod tests {
    use super::*;
    use ariolos_lex::Mode;

    /// The tokens between the `<` and `>` of the first figure group in `text`.
    fn inside(text: &str) -> Option<Vec<Token>> {
        let toks = ariolos_lex::tokenize(&format!("\\figuremode {{ {text} }}"));
        let bracket = |kind: Kind| {
            toks.iter()
                .position(|t| t.kind == kind && t.mode == Mode::Figure)
        };
        let (open, close) = (bracket(Kind::AngleOpen)?, bracket(Kind::AngleClose)?);
        Some(toks[open + 1..close].to_vec())
    }

    fn group(text: &str) -> Vec<Figure> {
        parse_group(&inside(text).unwrap()).unwrap()
    }

    fn shown(fs: &[Figure]) -> Vec<String> {
        fs.iter()
            .map(|f| {
                let el = figure_el(f);
                el.children
                    .iter()
                    .map(|c| format!("{}={}", c.name, c.text.clone().unwrap_or_default()))
                    .collect::<Vec<_>>()
                    .join(",")
            })
            .collect()
    }

    #[test]
    fn figures_with_accidentals_and_strokes() {
        assert_eq!(
            shown(&group("<6 4\\+ 2>")),
            vec![
                "figure-number=6",
                "prefix=plus,figure-number=4",
                "figure-number=2"
            ]
        );
        assert_eq!(shown(&group("<_+>")), vec!["prefix=sharp"]);
        assert_eq!(shown(&group("<_!>")), vec!["prefix=natural"]);
        assert_eq!(shown(&group("<7->")), vec!["prefix=flat,figure-number=7"]);
        assert_eq!(shown(&group("<5/>")), vec!["figure-number=5,suffix=slash"]);
        assert_eq!(
            shown(&group("<6\\\\>")),
            vec!["figure-number=6,suffix=back-slash"]
        );
        assert_eq!(
            shown(&group("<6++>")),
            vec!["prefix=double-sharp,figure-number=6"]
        );
        let mut g = group("<6- 4\\+>");
        for f in &mut g {
            f.alter_after = true;
        }
        assert_eq!(
            shown(&g),
            vec!["figure-number=6,suffix=flat", "prefix=plus,figure-number=4"]
        );
        g[1].plus_after = true;
        assert_eq!(shown(&g[1..]), vec!["figure-number=4,suffix=plus"]);
    }

    /// LilyPond 2.26 refuses `<+6>` and `<6 4~>`; markup figures are not read.
    #[test]
    fn unreadable_groups() {
        let parsed = |text: &str| parse_group(&inside(text)?);
        assert!(parsed("<+6>").is_none());
        assert!(parsed("<\\+ 6>").is_none());
        assert!(parsed("<6 4~>").is_none());
        assert!(parsed("<6 \\markup { x }>").is_none());
        assert_eq!(parsed("<[6 4] %{ x %} _+>").map(|g| g.len()), Some(3));
    }

    #[test]
    fn extenders_continue_equal_figures() {
        let mut a = group("<6 4>");
        let mut b = group("<6 3>");
        let mut c = group("<6 3\\!>");
        link(&mut a, &mut b);
        link(&mut b, &mut c);
        assert_eq!(a[0].extend, Some("start"));
        assert_eq!(b[0].extend, Some("continue"));
        assert_eq!(c[0].extend, Some("stop"));
        assert_eq!((a[1].extend, b[1].extend, c[1].extend), (None, None, None));
        assert_eq!(shown(&c), vec!["extend=", "figure-number=3"]);
        let el = element(&[], Some("2".into()));
        assert_eq!(el.attrs, vec![("print-object", "no".to_string())]);
    }
}
