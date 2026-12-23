//! T9, spelling: the v1 spelling of constructs the model reads in two ways.
//!
//! - Grace notes get braces: `\acciaccatura d'8 c'4` becomes `\acciaccatura { d'8 } c'4`
//!   (`braced = true`); LilyPond reads both the same.
//! - `\mark "text"` becomes `\sectionLabel "text"` (the meaning check allows this difference
//!   only with its report entry). So does `\mark \markup M` when M is one string or bare words
//!   with only formatting commands (`\mark \markup { \bold "Refrain" }`, `\bold 2. Strophe`:
//!   words joined by single spaces, as LilyPond prints them); the formatting goes and is
//!   reported, and the meaning check lets such a label stand for its bold rehearsal mark.
//! - "cresc.", "dim." and "decresc." written as text on a note, chord, rest or spacer
//!   (`_\markup { \italic "cresc." }`, `\markup \italic { cresc. }`, `_"cresc."`) become
//!   `\cresc`, `\dim`, `\decresc` (`_` and `-`: they take the dynamics line), in
//!   place, so after the note's dynamics. LilyPond prints that as the italic word with dashes
//!   and plays a crescendo to the next dynamic, which our player already does for the word;
//!   the meaning check allows exactly the dashes. Only where LilyPond ends the command where
//!   the word ends: the next dynamic event of the same voice (the rest of the bar, then the
//!   stream's later bars; inside `<< \\ >>` that voice only, in that bar) sets a level or
//!   starts a hairpin, no hairpin is open at the text, and the note carries no other dynamic
//!   after it nor any hairpin.
//! - Constructs outside strict notation stay as they are; the strict check refuses them.
//!
//! Report: `ly.grace_braced` (bars), `ly.section_label` (bars or the assembly),
//! `ly.mark_markup` (bars, details the formatting commands dropped), `ly.text_cresc` (bars from
//! the text to its ending, details the commands written and `italic` where the word was
//! upright).
//! Refusals: `mark.markup` (any other `\mark`: `\box`, `\circle`, a glyph, several strings,
//! several words a `\column` sets on lines of their own, a number: a section label is one plain
//! string), `text.cresc` (a crescendo word with no strict spelling such as "cresc" or
//! "crescendo", other formatting, a word above the staff (`^`: `\cresc` takes no side), a text
//! on a chord member, a whole-bar rest or in music whose
//! voices the scan does not follow, or one the conditions above do not hold for: `\cresc` would
//! then print or sound otherwise).

use ariolos_score::model::{Dir, Item, Post, Verbatim};
use ariolos_score::printer::quote;

use crate::ir::Doc;
use crate::report::{CrescText, Issue};
use crate::transforms::visit::{self, Place};
use crate::LyError;

/// "cresc." or "dim." written as text (`_\markup { \italic "cresc." }`, `_"cresc."`).
fn hairpin_word(text: &str) -> bool {
    let t = text.trim().trim_matches('"').trim().to_lowercase();
    ["cresc", "decresc", "dim", "crescendo", "diminuendo"]
        .iter()
        .any(|w| t == *w || t == format!("{w}."))
}

/// The text of `\markup { \italic "x" }`, `\markup \italic "x"`, `\markup "x"` (one string)
/// and `\markup { \italic { x } }` (one bare word), and whether `\italic` was there.
fn markup_text(lily: &str) -> Option<(String, bool)> {
    let mut body = lily.trim().strip_prefix("\\markup")?.trim();
    let mut italic = false;
    loop {
        if let Some(b) = body.strip_prefix('{').and_then(|b| b.strip_suffix('}')) {
            body = b.trim();
        } else if let Some(b) = body.strip_prefix("\\italic") {
            body = b.trim();
            italic = true;
        } else {
            break;
        }
    }
    if let Some(inner) = body.strip_prefix('"').and_then(|b| b.strip_suffix('"')) {
        return (!inner.contains(['"', '\\'])).then(|| (inner.to_string(), italic));
    }
    let word =
        !body.is_empty() && !body.contains(|c: char| c.is_whitespace() || "\"\\#${}".contains(c));
    word.then(|| (body.to_string(), italic))
}

/// The crescendo word of a text post, with whether it was italic; `None` for other posts.
fn cresc_post(p: &Post) -> Option<(String, bool)> {
    let (text, italic) = match p {
        Post::Text { text, .. } => (text.trim().trim_matches('"').to_string(), false),
        Post::Markup { lily, .. } => match markup_text(lily) {
            Some(t) => t,
            // The word with other formatting (`\bold "cresc."`) has no spelling.
            None => {
                let (text, _) = crate::transforms::file::single_run(lily, true)?;
                return hairpin_word(&text).then(|| (String::new(), false));
            }
        },
        _ => return None,
    };
    hairpin_word(&text).then_some((text, italic))
}

/// The command that prints `word` as LilyPond's text crescendo does.
fn cresc_command(word: &str) -> Option<&'static str> {
    match word {
        "cresc." => Some("cresc"),
        "dim." => Some("dim"),
        "decresc." => Some("decresc"),
        _ => None,
    }
}

fn posts_say_cresc(posts: Option<&[Post]>) -> bool {
    posts.unwrap_or(&[]).iter().any(|p| cresc_post(p).is_some())
}

/// The text of `\mark "text"` (its escapes read as LilyPond reads them), or of `\mark \markup M` with one run of text
/// ([`single_run`](crate::transforms::file::single_run), bare words allowed) with the
/// formatting commands the label drops; `None` for any other `\mark`.
fn mark_text(lily: &str) -> Option<(String, Option<Vec<String>>)> {
    let rest = lily.trim().strip_prefix("\\mark")?.trim();
    if rest.starts_with("\\markup") {
        return crate::transforms::file::single_run(rest, true).map(|(t, d)| (t, Some(d)));
    }
    let inner = rest.strip_prefix('"')?.strip_suffix('"')?;
    let out = crate::transforms::file::string_text(inner, true)?;
    Some((out, None))
}

/// A section label written for a `\mark`, for the report.
struct Label {
    place: Place,
    text: String,
    /// For `\mark \markup`, the formatting commands it dropped.
    dropped: Option<Vec<String>>,
}

/// See the module documentation.
pub fn apply(doc: &mut Doc<'_>) -> Result<(), LyError> {
    let mut refused: Vec<Issue> = Vec::new();
    let mut braced: Vec<Option<String>> = Vec::new();
    let mut labels: Vec<Label> = Vec::new();
    visit::all_lists(&mut doc.score, &mut |place, items| {
        for it in items.iter_mut() {
            match it {
                Item::Grace(g) if g.braced.is_some() => {
                    g.braced = None;
                    braced.push(place.bar().map(str::to_string));
                }
                Item::AfterGrace(a) if a.braced.is_some() => {
                    a.braced = None;
                    braced.push(place.bar().map(str::to_string));
                }
                Item::Verbatim(v) if v.kind == "mark" => match mark_text(&v.lily) {
                    Some((text, dropped)) => {
                        *v = Verbatim {
                            kind: "section_label".to_string(),
                            lily: format!("\\sectionLabel {}", quote(&text)),
                        };
                        labels.push(Label {
                            place: place.clone(),
                            text,
                            dropped,
                        });
                    }
                    None => refused.push(Issue::new("mark.markup").at(&place.at())),
                },
                // A crescendo text outside a bar has no stream to end in.
                Item::Note(n) if place.bar().is_none() && posts_say_cresc(n.post.as_deref()) => {
                    refused.push(Issue::new("text.cresc").at(&place.at()));
                }
                Item::Chord(c)
                    if place.bar().is_none()
                        && (posts_say_cresc(c.post.as_deref())
                            || c.notes.iter().any(|n| posts_say_cresc(n.post.as_deref()))) =>
                {
                    refused.push(Issue::new("text.cresc").at(&place.at()));
                }
                Item::Rest(r) if place.bar().is_none() && posts_say_cresc(r.post.as_deref()) => {
                    refused.push(Issue::new("text.cresc").at(&place.at()));
                }
                Item::Mrest(r) | Item::Skip(r)
                    if place.bar().is_none() && posts_say_cresc(r.post.as_deref()) =>
                {
                    refused.push(Issue::new("text.cresc").at(&place.at()));
                }
                _ => {}
            }
        }
    });
    let written = match cresc_texts(doc) {
        Ok(w) => w,
        Err(mut v) => {
            refused.append(&mut v);
            Vec::new()
        }
    };
    if !refused.is_empty() {
        refused.dedup();
        return Err(refused.into());
    }
    for bar in braced {
        doc.report.add("ly.grace_braced", bar.as_deref(), None);
    }
    for l in labels {
        match &l.place {
            Place::Bar { label, .. } => doc.report.add("ly.section_label", Some(label), None),
            other => doc.report.add("ly.section_label", None, Some(&other.at())),
        }
        let Some(dropped) = &l.dropped else { continue };
        let bars: Vec<&str> = l.place.bar().into_iter().collect();
        let details: Vec<&str> = dropped.iter().map(String::as_str).collect();
        doc.report.add_details("ly.mark_markup", &bars, &details);
        if dropped.iter().any(|d| d == "\\bold") {
            doc.report.label_unbolded(&l.text);
        }
    }
    for w in written {
        let bars: Vec<&str> = w.bars.iter().map(String::as_str).collect();
        let mut details = vec![w.command];
        if w.text.italic {
            details.push("italic");
        }
        doc.report.add_details("ly.text_cresc", &bars, &details);
        doc.report.cresc_written(w.text);
    }
    Ok(())
}

// ---- crescendo texts ---------------------------------------------------------------------------

/// A dynamic event of one voice, in written order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dyn {
    /// A dynamic that sets a level.
    Level,
    /// An accent (`\sf`, `\sfz`, `\fz`, `\rf` ...): our player's crescendo for the word runs
    /// through it, `\cresc` stops there.
    Accent,
    /// A hairpin or text crescendo start.
    Start,
    /// `\!`.
    Stop,
    /// A crescendo text (the `n`-th of the stream).
    Text(usize),
    /// Music this rule does not follow (a context, a repeat, `<< >>` without `\\`).
    Opaque,
}

/// One event: its bar (index into the stream's bars), its voice and what it is.
#[derive(Debug, Clone)]
struct Ev {
    bar: usize,
    voice: Vec<usize>,
    kind: Dyn,
}

/// A text found in a stream: where, its word and side, and whether it may be converted.
#[derive(Debug, Clone)]
struct Found {
    word: String,
    italic: bool,
    dir: Option<Dir>,
    /// Why it stays a refusal (checked before the scan).
    bad: bool,
}

/// Per crescendo text of a stream, in order, the command it becomes and its side; `None`
/// leaves it.
type Plan = [Option<(&'static str, Option<Dir>)>];

/// A converted text, for the report.
struct Written {
    command: &'static str,
    bars: Vec<String>,
    text: CrescText,
}

fn dynamic_kind(value: &str) -> Dyn {
    const LEVELS: &[&str] = &[
        "ppppp", "pppp", "ppp", "pp", "p", "mp", "mf", "f", "ff", "fff", "ffff", "fffff", "fp",
        "sfp", "pf", "sp", "spp", "n",
    ];
    if LEVELS.contains(&value) {
        Dyn::Level
    } else {
        Dyn::Accent
    }
}

fn hairpin_kind(value: &str) -> Dyn {
    match value {
        "!" | "endcr" | "enddecr" => Dyn::Stop,
        _ => Dyn::Start,
    }
}

/// The events of `posts` in order; a crescendo text gets the next index and is recorded.
/// `inner`: the posts of a chord member, where a text is refused.
fn post_events(
    posts: &mut Option<Vec<Post>>,
    at: (usize, &[usize]),
    inner: bool,
    convert: Option<&Plan>,
    texts: &mut Vec<Found>,
    out: &mut Vec<Ev>,
) {
    let Some(list) = posts.as_mut() else { return };
    let ev = |kind| Ev {
        bar: at.0,
        voice: at.1.to_vec(),
        kind,
    };
    // Whether the note carries a hairpin, or a dynamic after a text.
    let hairpin = list.iter().any(|p| matches!(p, Post::Hairpin { .. }));
    let mut seen_text: Vec<usize> = Vec::new();
    for p in list.iter_mut() {
        if let Some((word, italic)) = cresc_post(p) {
            let n = texts.len();
            let dir = match p {
                Post::Text { dir, .. } | Post::Markup { dir, .. } => *dir,
                _ => None,
            };
            texts.push(Found {
                word,
                italic,
                dir,
                bad: inner || hairpin,
            });
            if let Some(Some((command, dir))) = convert.and_then(|c| c.get(n)) {
                *p = Post::Hairpin {
                    value: command.to_string(),
                    dir: *dir,
                };
            }
            seen_text.push(n);
            out.push(ev(Dyn::Text(n)));
            continue;
        }
        match p {
            Post::Dynamic { value, .. } => {
                for &n in &seen_text {
                    texts[n].bad = true;
                }
                out.push(ev(dynamic_kind(value)));
            }
            Post::Hairpin { value, .. } => out.push(ev(hairpin_kind(value))),
            _ => {}
        }
    }
}

/// Walks `items` in written order, collecting dynamic events by voice; with `convert`, the
/// texts it says are rewritten in place.
fn walk(
    items: &mut [Item],
    bar: usize,
    voice: &mut Vec<usize>,
    sims: &mut usize,
    convert: Option<&Plan>,
    texts: &mut Vec<Found>,
    out: &mut Vec<Ev>,
) {
    for it in items.iter_mut() {
        let at = (bar, voice.as_slice());
        match it {
            Item::Note(n) => post_events(&mut n.post, at, false, convert, texts, out),
            Item::Rest(r) => post_events(&mut r.post, at, false, convert, texts, out),
            Item::Skip(r) => post_events(&mut r.post, at, false, convert, texts, out),
            // A whole-bar rest's text is a different grob.
            Item::Mrest(r) => post_events(&mut r.post, at, true, convert, texts, out),
            Item::Chord(c) => {
                for n in &mut c.notes {
                    post_events(&mut n.post, at, true, convert, texts, out);
                }
                post_events(&mut c.post, at, false, convert, texts, out);
            }
            Item::Tuplet(t) => walk(&mut t.items, bar, voice, sims, convert, texts, out),
            Item::Grace(g) => walk(&mut g.items, bar, voice, sims, convert, texts, out),
            Item::AfterGrace(a) => {
                walk(
                    std::slice::from_mut(&mut *a.main),
                    bar,
                    voice,
                    sims,
                    convert,
                    texts,
                    out,
                );
                walk(&mut a.items, bar, voice, sims, convert, texts, out);
            }
            Item::Seq(g) => walk(&mut g.items, bar, voice, sims, convert, texts, out),
            Item::Sim(g) if g.items.iter().any(|x| matches!(x, Item::VoiceSep(_))) => {
                // Each part of `<< \\ >>` is a Voice of its own.
                *sims += 1;
                let id = *sims;
                let mut k = 0;
                for x in g.items.iter_mut() {
                    if matches!(x, Item::VoiceSep(_)) {
                        k += 1;
                        continue;
                    }
                    voice.extend([id, k]);
                    walk(
                        std::slice::from_mut(x),
                        bar,
                        voice,
                        sims,
                        convert,
                        texts,
                        out,
                    );
                    voice.truncate(voice.len() - 2);
                }
            }
            Item::Sim(_)
            | Item::Context(_)
            | Item::Repeat(_)
            | Item::Mode(_)
            | Item::Lyricsto(_)
            | Item::Addlyrics(_) => {
                // Music whose voices this rule does not follow: its texts are refused, and
                // no crescendo is ended or left open through it.
                let mut inner = Vec::new();
                visit::lists_in(it, &mut |l| texts_in(l, &mut inner));
                *sims += 1;
                let mut own = voice.clone();
                own.extend([*sims, usize::MAX]);
                for t in inner {
                    out.push(Ev {
                        bar,
                        voice: own.clone(),
                        kind: Dyn::Text(texts.len()),
                    });
                    texts.push(t);
                }
                out.push(Ev {
                    bar,
                    voice: voice.clone(),
                    kind: Dyn::Opaque,
                });
            }
            _ => {}
        }
    }
}

/// The crescendo texts directly in `items` (the posts of its notes, chords and rests), all
/// marked as refused.
fn texts_in(items: &mut [Item], texts: &mut Vec<Found>) {
    for it in items.iter() {
        let posts: Vec<&Option<Vec<Post>>> = match it {
            Item::Note(n) => vec![&n.post],
            Item::Rest(r) => vec![&r.post],
            Item::Skip(r) | Item::Mrest(r) => vec![&r.post],
            Item::Chord(c) => std::iter::once(&c.post)
                .chain(c.notes.iter().map(|n| &n.post))
                .collect(),
            _ => Vec::new(),
        };
        for p in posts.into_iter().flatten().flatten() {
            if let Some((word, italic)) = cresc_post(p) {
                texts.push(Found {
                    word,
                    italic,
                    dir: None,
                    bad: true,
                });
            }
        }
    }
}

/// Converts the crescendo texts of every stream where LilyPond ends the command where the
/// word ends (module documentation); `Err` with a `text.cresc` refusal per text it cannot.
fn cresc_texts(doc: &mut Doc<'_>) -> Result<Vec<Written>, Vec<Issue>> {
    let streams = doc.score.streams.clone();
    let mut refused = Vec::new();
    let mut written = Vec::new();
    for stream in &streams {
        // The stream's bars in measure order.
        let labels: Vec<String> = doc
            .score
            .measures
            .iter()
            .filter(|m| m.bars.contains_key(stream))
            .map(|m| m.label.clone())
            .collect();
        let read = |doc: &mut Doc<'_>, convert: Option<&Plan>| -> (Vec<Found>, Vec<Ev>) {
            let mut texts = Vec::new();
            let mut evs = Vec::new();
            let mut sims = 0;
            let mut k = 0;
            for m in &mut doc.score.measures {
                let Some(ariolos_score::model::Bar::Structured(b)) = m.bars.get_mut(stream) else {
                    if m.bars.contains_key(stream) {
                        k += 1;
                    }
                    continue;
                };
                walk(
                    &mut b.items,
                    k,
                    &mut Vec::new(),
                    &mut sims,
                    convert,
                    &mut texts,
                    &mut evs,
                );
                k += 1;
            }
            (texts, evs)
        };
        let (texts, evs) = read(doc, None);
        if texts.is_empty() {
            continue;
        }
        let mut plan: Vec<Option<(&'static str, Option<Dir>)>> = vec![None; texts.len()];
        let mut found: Vec<Written> = Vec::new();
        for (i, e) in evs.iter().enumerate() {
            let Dyn::Text(n) = e.kind else { continue };
            let t = &texts[n];
            let at = format!("{stream}.{}", labels[e.bar]);
            let Some(command) = cresc_command(&t.word).filter(|_| !t.bad) else {
                refused.push(Issue::new("text.cresc").at(&at));
                continue;
            };
            // No hairpin open at the text: the voice's last dynamic event before it.
            let before = evs[..i]
                .iter()
                .rev()
                .filter(|x| x.voice == e.voice)
                .find(|x| x.kind != Dyn::Accent);
            let open = matches!(
                before.map(|x| x.kind),
                Some(Dyn::Start | Dyn::Text(_) | Dyn::Opaque)
            );
            // The ending: the voice's next dynamic event.
            let next = evs[i + 1..].iter().find(|x| x.voice == e.voice);
            let ending = match next {
                Some(x) if matches!(x.kind, Dyn::Level | Dyn::Start | Dyn::Text(_)) => Some(x),
                _ => None,
            };
            let (Some(end), false) = (ending, open) else {
                refused.push(Issue::new("text.cresc").at(&at));
                continue;
            };
            // `\cresc` takes no side (`music.side`): a word above the staff has no
            // strict spelling.
            if t.dir == Some(Dir::Up) {
                refused.push(Issue::new("text.cresc").at(&at));
                continue;
            }
            plan[n] = Some((command, None));
            found.push(Written {
                command: match command {
                    "cresc" => "\\cresc",
                    "dim" => "\\dim",
                    _ => "\\decresc",
                },
                bars: labels[e.bar..=end.bar].to_vec(),
                text: CrescText {
                    stream: stream.clone(),
                    label: labels[e.bar].clone(),
                    until: labels[end.bar].clone(),
                    italic: !t.italic,
                },
            });
        }
        if refused.is_empty() {
            read(doc, Some(&plan));
            written.extend(found);
        }
    }
    if refused.is_empty() {
        Ok(written)
    } else {
        Err(refused)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_and_hairpin_words_are_read() {
        let text = |l: &str| mark_text(l).map(|(t, _)| t);
        assert_eq!(text("\\mark \"Larghetto\""), Some("Larghetto".into()));
        assert_eq!(
            mark_text("\\mark \\markup { \\bold \"A\" }"),
            Some(("A".into(), Some(vec!["\\bold".into()])))
        );
        assert_eq!(
            text("\\mark \\markup { \\bold 2. Strophe }"),
            Some("2. Strophe".into())
        );
        assert_eq!(text("\\mark \\markup { \\box \"A\" }"), None);
        assert_eq!(text("\\mark \\markup { \\circle \"A\" }"), None);
        assert_eq!(
            text("\\mark \\markup { \\musicglyph \"scripts.segno\" }"),
            None
        );
        assert_eq!(text("\\mark \\markup { \\bold \"A\" \"B\" }"), None);
        assert_eq!(text("\\mark #3"), None);
        assert!(hairpin_word("\"cresc.\""));
        assert!(!hairpin_word("\"dolce\""));
        assert_eq!(
            markup_text("\\markup { \\italic \"cresc.\" }"),
            Some(("cresc.".into(), true))
        );
        assert_eq!(
            markup_text("\\markup { \\italic { cresc. } }"),
            Some(("cresc.".into(), true))
        );
        assert_eq!(
            markup_text("\\markup \"dim.\""),
            Some(("dim.".into(), false))
        );
        assert_eq!(markup_text("\\markup { \\bold \"cresc.\" }"), None);
        assert_eq!(cresc_command("cresc"), None);
        assert_eq!(cresc_command("crescendo"), None);
    }

    /// A strict-shaped flute piece of three bars (one voice in bar 2 when `voices`).
    fn piece(bar1: &str, bar2: &str, bar3: &str) -> String {
        format!(
            "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ title = \"C\" tagline = ##f }}\n\
             mel.1 = {{ {bar1} }}\nmel.2 = {{ {bar2} }}\nmel.3 = {{ {bar3} }}\n\
             melody = {{ \\clef treble \\key c \\major \\time 4/4 \\mel.1 | \\mel.2 | \\mel.3 | \\bar \"|.\" }}\n\
             \\score {{\n  \\new Staff \\with {{ midiInstrument = \"flute\" }} \\melody\n  \\layout {{}}\n  \\midi {{}}\n}}\n"
        )
    }

    fn import(src: &str) -> Result<crate::LyImport, Vec<String>> {
        match crate::import_ly(src, &crate::Options::default()) {
            Ok(r) => Ok(r),
            Err(LyError::Refused(v)) => Err(v.into_iter().map(|i| i.code).collect()),
            Err(e) => panic!("{e:?}"),
        }
    }

    #[test]
    fn a_crescendo_text_becomes_its_command_where_lilypond_ends_it_there() {
        for (what, bars, written) in [
            (
                "ended by a level in a later bar",
                [
                    "c''2\\p_\\markup { \\italic \"cresc.\" } d''2",
                    "e''1",
                    "g''1\\f",
                ],
                "c''2\\p\\cresc",
            ),
            (
                "ended by a hairpin",
                [
                    "c''2\\p_\\markup { \\italic \"cresc.\" } d''2",
                    "e''1\\>",
                    "g''1\\pp",
                ],
                "c''2\\p\\cresc",
            ),
            (
                "on a spacer",
                [
                    "c''2\\p s2_\\markup { \\italic \"dim.\" }",
                    "e''1\\pp",
                    "g''1",
                ],
                "s2\\dim",
            ),
            (
                "in one voice of << \\\\ >>, ended in that voice",
                [
                    "<< { c''2\\p_\\markup { \\italic \"cresc.\" } d''2\\f } \\\\ { a'1\\p } >>",
                    "e''1",
                    "g''1",
                ],
                "c''2\\p\\cresc",
            ),
        ] {
            let src = piece(bars[0], bars[1], bars[2]);
            match import(&src) {
                Ok(r) => assert!(r.text.contains(written), "{what}: {}", r.text),
                Err(codes) => panic!("{what}: {codes:?}"),
            }
        }
    }

    #[test]
    fn a_crescendo_text_lilypond_would_end_elsewhere_is_refused() {
        let text = "_\\markup { \\italic \"cresc.\" }";
        for (what, bars) in [
            (
                "no ending",
                [format!("c''2\\p{text} d''2"), "e''1".into(), "g''1".into()],
            ),
            (
                "ended by \\!",
                [
                    format!("c''2\\p{text} d''2"),
                    "e''1\\!".into(),
                    "g''1\\f".into(),
                ],
            ),
            (
                "ended by an accent",
                [
                    format!("c''2\\p{text} d''2"),
                    "e''1\\sf".into(),
                    "g''1\\f".into(),
                ],
            ),
            (
                "a hairpin open at the text",
                [
                    format!("c''2\\p\\< d''2{text}"),
                    "e''1".into(),
                    "g''1\\f".into(),
                ],
            ),
            (
                "a dynamic after the text",
                [
                    format!("c''2{text}\\p d''2"),
                    "e''1".into(),
                    "g''1\\f".into(),
                ],
            ),
            (
                "a hairpin on the note",
                [
                    format!("c''2\\p{text}\\> d''2"),
                    "e''1".into(),
                    "g''1\\f".into(),
                ],
            ),
            (
                "a word above the staff",
                [
                    "c''2\\p^\\markup { \\italic \"cresc.\" } d''2".into(),
                    "e''1".into(),
                    "g''1\\f".into(),
                ],
            ),
            (
                "a word without its spelling",
                [
                    "c''2\\p_\\markup { \\italic \"crescendo\" } d''2".into(),
                    "e''1".into(),
                    "g''1\\f".into(),
                ],
            ),
            (
                "other formatting",
                [
                    "c''2\\p_\\markup { \\bold \"cresc.\" } d''2".into(),
                    "e''1".into(),
                    "g''1\\f".into(),
                ],
            ),
            (
                "on a chord member",
                [
                    format!("<c''{text} e''>2\\p d''2"),
                    "e''1".into(),
                    "g''1\\f".into(),
                ],
            ),
            (
                "in << >> without \\\\, music this rule does not follow",
                [
                    format!("<< {{ c''1\\p }} {{ s2 s2{text} }} >>"),
                    "e''1".into(),
                    "g''1\\f".into(),
                ],
            ),
            (
                "ended only in the other voice",
                [
                    format!("<< {{ c''2\\p{text} d''2 }} \\\\ {{ a'2 b'2\\f }} >>"),
                    "e''1".into(),
                    "g''1\\f".into(),
                ],
            ),
        ] {
            let src = piece(&bars[0], &bars[1], &bars[2]);
            assert_eq!(
                import(&src).err(),
                Some(vec!["text.cresc".to_string()]),
                "{what}"
            );
        }
    }
}
