//! Music items: events, post-events and the commands that may appear inside bars.

use ariolos_lex::{Class, Kind, Mode, Token};

use super::text::*;
use super::{
    hard, mul_scale, parse_length, scale_of, Category, ChordHead, Ctx, Fail, LastNote, Octaves,
    Parser, RawDur, RawPitch, R,
};
use crate::model::*;

/// english note name to (step, alteration in quarter tones) and whether it is canonical.
fn pitch_name(name: &str) -> Option<(Step, i8, bool)> {
    let mut chars = name.chars();
    let step = match chars.next()? {
        'c' => Step::C,
        'd' => Step::D,
        'e' => Step::E,
        'f' => Step::F,
        'g' => Step::G,
        'a' => Step::A,
        'b' => Step::B,
        _ => return None,
    };
    let suffix = chars.as_str();
    let halves = match suffix {
        "" => 0,
        "s" | "sharp" | "-sharp" => 2,
        "ss" | "x" | "sharpsharp" | "-sharpsharp" => 4,
        "f" | "flat" | "-flat" => -2,
        "ff" | "flatflat" | "-flatflat" => -4,
        "qs" => 1,
        "qf" => -1,
        "tqs" => 3,
        "tqf" => -3,
        _ => return None,
    };
    let canonical = matches!(
        suffix,
        "" | "s" | "ss" | "f" | "ff" | "qs" | "qf" | "tqs" | "tqf"
    );
    Some((step, halves, canonical))
}

fn dynamic(name: &str) -> Post {
    if is_hairpin(name) {
        Post::Hairpin {
            value: name.to_string(),
            dir: None,
        }
    } else {
        Post::Dynamic {
            value: name.to_string(),
            dir: None,
        }
    }
}

fn some_post(post: Vec<Post>) -> Option<Vec<Post>> {
    (!post.is_empty()).then_some(post)
}

/// Where post-events written after an item (after a space) go (export mode).
enum Late<'m> {
    /// The post-events of that event; `true` when it is inside `{ }` (the text moves, a
    /// finding `L1.late_post`).
    Slot(&'m mut Option<Vec<Post>>, bool),
    /// They stand alone: onto the next event ([`landing`]).
    Standalone,
    /// Not clear which event LilyPond puts them on.
    Unclear,
    /// After verbatim music: not read here (they stay text, which the exporter reads with
    /// the text before them, `c4 -\tag #'x \p`).
    Keep,
}

/// LilyPond puts post-events written after an event on it, after a tuplet on its last event,
/// and after `{ }` on the last event of the music, also nested (`{ e4 g4 } ->` is
/// `{ e4 g4-> }`). After music that takes no time (a bar check, `\bar`, `\clef`, an empty
/// `{ }`, also last in `{ }`) and after a grace group they stand alone and go onto the next
/// event (`{ e4 g4 | } ->  f2` is `f2->`). Checked with LilyPond 2.26 (engraving).
fn late_target(item: &mut Item) -> Late<'_> {
    match item {
        Item::Note(Note { post, .. })
        | Item::Chord(Chord { post, .. })
        | Item::Rest(Rest { post, .. })
        | Item::Mrest(Spacing { post, .. })
        | Item::Skip(Spacing { post, .. })
        | Item::Tuplet(Tuplet { post, .. }) => Late::Slot(post, false),
        Item::Seq(Group { items }) => match items
            .iter_mut()
            .rev()
            .find(|i| !matches!(i, Item::Comment(_)))
        {
            None => Late::Standalone,
            Some(last) => match late_target(last) {
                Late::Slot(slot, _) => Late::Slot(slot, true),
                other => other,
            },
        },
        Item::Grace(_)
        | Item::Barcheck(_)
        | Item::Clef(_)
        | Item::Key(_)
        | Item::Time(_)
        | Item::Tempo(_)
        | Item::Partial(_)
        | Item::Barline(_)
        | Item::Ottava(_)
        | Item::Mark(_)
        | Item::Command(_)
        | Item::Change(_)
        | Item::Transposition(_) => Late::Standalone,
        Item::Verbatim(v) if takes_no_time(&v.kind) => Late::Standalone,
        Item::Verbatim(_) => Late::Keep,
        _ => Late::Unclear,
    }
}

/// Where standalone post-events written before an item go (export mode).
enum Landing<'m> {
    /// The post-events of the first event that starts with the item.
    Event(&'m mut Option<Vec<Post>>),
    /// The item holds no event and takes no time: they wait for what follows.
    Later,
    /// Not clear which event LilyPond puts them on (`<< >>`, `\repeat`, `\new`, a
    /// variable, verbatim music ...).
    Unclear,
}

/// LilyPond engraves a standalone post-event on the event that starts where it stands, also
/// inside nested music: `\ff { c2 }` and `\ff \grace { d16 } c2` on the first note of the
/// music, `\ff \tuplet 3/2 { c8 d e }` on c (written after the tuplet it is on e),
/// `\ff \afterGrace c2 { d16 }` on c. Checked with LilyPond 2.26 (MIDI and engraving), also
/// the items that take no time.
fn landing(item: &mut Item) -> Landing<'_> {
    match item {
        Item::Note(Note { post, .. })
        | Item::Chord(Chord { post, .. })
        | Item::Rest(Rest { post, .. })
        | Item::Skip(Spacing { post, .. }) => Landing::Event(post),
        // On a whole-bar rest LilyPond engraves a standalone post-event elsewhere than one
        // written on it (`| -> R2` against `R2->`).
        Item::Mrest(_) => Landing::Unclear,
        Item::Seq(Group { items })
        | Item::Grace(Grace { items, .. })
        | Item::Tuplet(Tuplet { items, .. }) => landing_in(items),
        Item::AfterGrace(AfterGrace { main, .. }) => match landing(main) {
            Landing::Later => Landing::Unclear,
            other => other,
        },
        Item::Comment(_)
        | Item::Barcheck(_)
        | Item::Clef(_)
        | Item::Key(_)
        | Item::Time(_)
        | Item::Tempo(_)
        | Item::Partial(_)
        | Item::Barline(_)
        | Item::Ottava(_)
        | Item::Mark(_)
        | Item::Command(_)
        | Item::Change(_)
        | Item::Transposition(_) => Landing::Later,
        Item::Verbatim(v) if takes_no_time(&v.kind) => Landing::Later,
        _ => Landing::Unclear,
    }
}

/// `<>`: an empty chord without a tremolo.
fn is_empty_chord(item: &Item) -> bool {
    matches!(item, Item::Chord(c) if c.notes.is_empty() && c.tremolo.is_none())
}

fn landing_in(items: &mut [Item]) -> Landing<'_> {
    for item in items {
        match landing(item) {
            Landing::Later => continue,
            other => return other,
        }
    }
    Landing::Later
}

/// Verbatim kinds that hold no music: property settings, marks, `\after d \p` (its music
/// follows as an item of its own).
fn takes_no_time(kind: &str) -> bool {
    matches!(
        kind,
        "override"
            | "set"
            | "after"
            | "time"
            | "time_grouping"
            | "accidental_style"
            | "mark"
            | "segno"
            | "coda"
            | "section_label"
            | "jump"
            | "text_mark"
            | "instrument"
            | "ottava"
            | "voicing_reset"
    )
}

/// `\language`, wherever it stands.
pub(super) fn is_language_command(t: &Token) -> bool {
    is_command(t, "language")
}

fn accidental(text: &str) -> Accidental {
    if text == "!" {
        Accidental::Force
    } else {
        Accidental::Cautionary
    }
}

impl<'a> Parser<'a> {
    // ---- sequences --------------------------------------------------------------------------------

    pub(super) fn items(&mut self, ctx: Ctx, until: fn(&Token) -> bool) -> R<Vec<Item>> {
        let mut items = Vec::new();
        // Export mode: standalone post-events waiting for the next event. Each move onto an
        // event is an `L1.late_post` finding: the model has them where the text has not.
        let mut standalone: Vec<Post> = Vec::new();
        // Export mode: empty chords `<>` whose post-events wait for the event that starts at
        // their moment ([`Parser::fold_empty_chords`]), as (index in `items`, log index).
        let mut empties: Vec<(usize, usize)> = Vec::new();
        // Left at the end of music this sequence does not continue (a part of `<< >>`).
        self.unattached_carry("end of the music");
        loop {
            let Some(t) = self.cur() else {
                return hard(Category::Unterminated);
            };
            if until(t) {
                // No later event in this sequence: LilyPond engraves them on the event after
                // it (`{ a2 a2 | \ff } c1`), if the music goes on there.
                self.carry.append(&mut standalone);
                return Ok(items);
            }
            if is_close(t) {
                return hard(Category::Unbalanced);
            }
            if ctx == Ctx::Free {
                if self.extended(ctx) && self.attach_late_posts(&mut items, &mut standalone)? {
                    continue;
                }
                let mark = self.mark();
                if self.extended(ctx) && self.at_command("resetRelativeOctave") {
                    match self.reset_relative_octave() {
                        Ok(true) => continue,
                        Ok(false) | Err(Fail::Free) => self.reset(&mark),
                        Err(e) => return Err(e),
                    }
                }
                // `\beamExceptions { 8[ 8 8] }` reads only the rhythm of its music, which is
                // no part of the music played: its bare durations need no note before them,
                // and they leave nothing to repeat.
                let rhythm = self.extended(ctx)
                    && items.last().is_some_and(|x| {
                        matches!(x, Item::Verbatim(v) if v.kind == "set:beamExceptions"
                            && v.lily.trim_end().ends_with("\\beamExceptions"))
                    });
                let outer = rhythm.then(|| (self.last_note.clone(), self.last_chord.clone()));
                if rhythm && self.last_note.is_none() {
                    self.last_note = Some(LastNote::Pitch(RawPitch {
                        step: Step::C,
                        alter: Alter::from_halves(0).expect("natural"),
                        octave: Some(4),
                    }));
                }
                let unresolved = self.export.as_ref().map_or(0, |e| e.unresolved);
                let read = self.item(ctx);
                if let Some((note, chord)) = outer {
                    (self.last_note, self.last_chord) = (note, chord);
                }
                match read {
                    Ok(mut item) => {
                        // Comments read between the item's command and its argument.
                        let hoisted = self.hoisted.split_off(mark.hoisted);
                        if !hoisted.is_empty() {
                            self.find("L1.comment_moved", String::new());
                        }
                        items.extend(hoisted.into_iter().map(Item::Comment));
                        let carried = std::mem::take(&mut self.carry);
                        self.land(&mut item, &mut standalone);
                        if !carried.is_empty() {
                            // From the end of the item's music on to the event after it, as
                            // LilyPond does after `{ }`, a grace group or a tuplet.
                            if !matches!(item, Item::Seq(_) | Item::Grace(_) | Item::Tuplet(_)) {
                                self.find("L1.unattached_post", "after this music".to_string());
                            }
                            standalone.extend(carried);
                        }
                        if self.extended(ctx) {
                            if is_empty_chord(&item) {
                                empties.push((items.len(), self.log.len() - 1));
                            } else if !empties.is_empty() {
                                self.fold_empty_chords(&mut items, &mut empties, &mut item);
                            }
                        }
                        items.push(item)
                    }
                    // Chord-mode music is read completely or not at all.
                    Err(Fail::Free) if !self.chord_mode => {
                        self.reset(&mark);
                        if let Some(e) = self.export.as_ref().filter(|e| e.unresolved > unresolved)
                        {
                            let what = e.last_unresolved;
                            self.find("L1.unresolved", what.to_string());
                        }
                        items.push(self.free_word());
                    }
                    Err(e) => return Err(e),
                }
            } else {
                items.push(self.item(ctx)?);
            }
        }
    }

    /// Export mode: `<>` takes no time in LilyPond, its post-events act at its moment (`<>\p
    /// c4` is `c4\p`; checked with LilyPond 2.26). When `item` is the event that starts
    /// there ([`landing`]), the post-events of the empty chords before it move onto it, in
    /// front of its own (`L1.late_post`), and the chords go. Before an item that takes no time
    /// they wait; before music where that is unclear, or at the end of the sequence, the
    /// chords stay (printed as `<>4\p`, which LilyPond reads with no length either).
    fn fold_empty_chords(
        &mut self,
        items: &mut Vec<Item>,
        empties: &mut Vec<(usize, usize)>,
        item: &mut Item,
    ) {
        match landing(item) {
            Landing::Event(slot) => {
                let mut posts: Vec<Post> = Vec::new();
                for &(k, _) in empties.iter() {
                    if let Item::Chord(c) = &mut items[k] {
                        posts.extend(c.post.take().unwrap_or_default());
                    }
                }
                posts.extend(slot.take().unwrap_or_default());
                *slot = some_post(posts);
                for &(k, log) in empties.iter().rev() {
                    items.remove(k);
                    self.log.remove(log);
                }
                empties.clear();
                self.find("L1.late_post", String::new());
            }
            Landing::Later => {}
            Landing::Unclear => empties.clear(),
        }
    }

    /// Export mode, at `\resetRelativeOctave p`: LilyPond's music of no length that, inside
    /// `\relative`, makes `p` (read as written) the pitch the next note is placed relative
    /// to; it does nothing elsewhere. With absolute pitches it has no use: read and dropped
    /// (the `\relative` around it is `ly.absolute`). `false` (nothing read) without a
    /// pitch after it.
    fn reset_relative_octave(&mut self) -> R<bool> {
        if !self.peek(1).is_some_and(is_pitch_head) {
            return Ok(false);
        }
        self.i += 1;
        let raw = self.pitch_tokens(Ctx::Free)?;
        if let (Some(Octaves::Relative(..)), Some(octave)) = (self.octaves, raw.octave) {
            self.octaves = Some(Octaves::Relative(raw.step, octave));
        }
        Ok(true)
    }

    /// Export mode: the standalone post-events before `item` go onto the event LilyPond
    /// engraves them on ([`landing`]). Where that is unclear they wait for the next event, as
    /// a finding `L1.unattached_post` (the importer refuses it).
    fn land(&mut self, item: &mut Item, standalone: &mut Vec<Post>) {
        if standalone.is_empty() {
            return;
        }
        match landing(item) {
            Landing::Event(slot) => {
                standalone.extend(slot.take().unwrap_or_default());
                *slot = Some(std::mem::take(standalone));
                self.find("L1.late_post", String::new());
            }
            Landing::Later => {}
            Landing::Unclear => self.find("L1.unattached_post", "before this music".to_string()),
        }
    }

    /// Export mode: post-events left at the end of music that nothing follows in the same
    /// sequence (the end of a variable, of a `\score`, of a part of `<< >>`). LilyPond
    /// engraves them on no note there, or on one this parse cannot tell (a variable used
    /// before more music): the model drops them, a finding `L1.unattached_post`.
    pub(super) fn unattached_carry(&mut self, detail: &str) {
        if !self.carry.is_empty() {
            self.carry.clear();
            self.find("L1.unattached_post", detail.to_string());
        }
    }

    /// Export mode: post-events after a space belong to the event before them. After a bar
    /// check or a command, or at the start of a sequence, they stand alone and LilyPond
    /// engraves them on the next event (`a2( | )a2` slurs the two notes; LilyPond warns
    /// "Unattached"). Returns whether any were read.
    fn attach_late_posts(&mut self, items: &mut [Item], standalone: &mut Vec<Post>) -> R<bool> {
        let late = self
            .cur()
            .is_some_and(|t| is_post_token(t) || t.kind == Kind::Direction);
        // An assigned variable shadows the built-in post-event of its name (`\coda`).
        let shadowed = self.cur().is_some_and(|t| {
            t.text.starts_with('\\')
                && self
                    .export
                    .as_ref()
                    .is_some_and(|e| e.vars.contains(after_first(&t.text)))
        });
        if !late || shadowed {
            return Ok(false);
        }
        let target = match items
            .iter_mut()
            .rev()
            .find(|i| !matches!(i, Item::Comment(_)))
        {
            None => Late::Standalone,
            Some(item) => late_target(item),
        };
        if matches!(target, Late::Keep) {
            return Ok(false);
        }
        let mark = self.mark();
        match self.post(Ctx::Free, false, None) {
            Ok(mut more) if !more.is_empty() => {
                match target {
                    Late::Slot(slot, moved) => {
                        slot.get_or_insert_with(Vec::new).append(&mut more);
                        if moved {
                            self.find("L1.late_post", String::new());
                        }
                    }
                    Late::Standalone => standalone.append(&mut more),
                    // The model drops them; the importer refuses the file.
                    Late::Unclear | Late::Keep => {
                        self.find("L1.unattached_post", "after this music".to_string())
                    }
                }
                Ok(true)
            }
            Ok(_) | Err(Fail::Free) => {
                self.reset(&mark);
                Ok(false)
            }
            Err(e) => Err(e),
        }
    }

    /// Fallback in free context: one glued token run, verbatim.
    fn free_word(&mut self) -> Item {
        let start = self.i;
        self.i += 1;
        while self
            .cur()
            .is_some_and(|t| !t.space && !is_open(t) && !is_close(t))
        {
            self.i += 1;
        }
        self.update_default_from(start..self.i);
        Item::Verbatim(Verbatim {
            kind: "other".to_string(),
            lily: self.join(start),
        })
    }

    /// The value of a top-level assignment or expression (free context).
    pub(super) fn free_value(&mut self) -> R<Item> {
        let mark = self.mark();
        match self.item(Ctx::Free) {
            Err(Fail::Free) => {
                self.reset(&mark);
                let start = self.i;
                let end = self.skip_value();
                self.update_default_from(start..end);
                Ok(Item::Verbatim(Verbatim {
                    kind: "other".to_string(),
                    lily: join(&self.toks[start..end]),
                }))
            }
            other => other,
        }
    }

    pub(super) fn item(&mut self, ctx: Ctx) -> R<Item> {
        self.enter()?;
        let item = self.item_inner(ctx);
        self.leave();
        item
    }

    /// A variable reference `\name` at the cursor.
    fn reference(&mut self, ctx: Ctx) -> R<Item> {
        let Some(t) = self.cur() else {
            return hard(Category::Malformed);
        };
        let x = t.text.as_str();
        let name = after_first(x);
        if ctx == Ctx::Bar {
            if self.helpers.contains(name) {
                // A zero-length helper (voiceUp = { \change Staff = "upper" \voiceOne }).
                self.i += 1;
                return Ok(Item::Ref(Ref {
                    name: name.to_string(),
                }));
            }
            return Err(Fail::Level3(format!("variable reference {x} inside a bar")));
        }
        self.i += 1;
        let mut name = name.to_string();
        if name.starts_with('"') {
            name = unquote(&name);
            self.find("L1.syntax", format!("quoted reference {x}"));
        }
        let reference = format!("\\{name}");
        if let Some((stream, label)) = bar_ref(&reference) {
            return Ok(Item::BarRef(BarRef {
                stream: stream.to_string(),
                label: label.to_string(),
            }));
        }
        Ok(Item::Ref(Ref { name }))
    }

    fn item_inner(&mut self, ctx: Ctx) -> R<Item> {
        let Some(t) = self.cur() else {
            return hard(Category::Malformed);
        };
        let x = t.text.as_str();
        let name = after_first(x);
        // Export mode: `\language` inside music switches the note names of everything after it
        // in the file. The model keeps the names of the top level, and the importer would move
        // music across the switch (assembly heads, regrouping, written-out references): refused.
        if self.export.is_some() && is_language_command(t) {
            return hard(Category::Language);
        }
        // Export mode: an assigned variable shadows the built-in of its name (`\coda`).
        if x.starts_with('\\')
            && t.kind != Kind::Reference
            && self.export.as_ref().is_some_and(|e| e.vars.contains(name))
        {
            return self.reference(ctx);
        }
        // `<c' e' g'>` stays a note chord, its pitches as written, and `c4 4` repeats the
        // chord (both read below).
        if self.chord_mode && is_pitch_head(t) {
            return self.chord_mode_chord(ctx);
        }
        match t.kind {
            Kind::LineComment | Kind::BlockComment => {
                self.i += 1;
                return Ok(Item::Comment(super::comment_item(t)));
            }
            _ if is_pitch_head(t) || is_drum_head(t) => return self.note(ctx),
            Kind::Rest => return self.rest(ctx),
            _ if is_length(t) => {
                // A duration without a pitch repeats the preceding note or chord.
                let Some(last) = self.last_note.clone() else {
                    self.unresolved("duration");
                    return Err(Self::fail(ctx, || "duration without a pitch".into()));
                };
                self.find("L1.syntax", "duration without a pitch".to_string());
                let (pitch, drum) = match last {
                    LastNote::Chord(heads) => return self.repeat_chord(ctx, heads),
                    LastNote::Pitch(p) => (Some(self.pitch(p)), None),
                    LastNote::Drum(d) => (None, Some(d)),
                };
                let raw = self.duration(ctx, true)?;
                let dur = self.dur(raw);
                let tremolo = self.tremolo()?;
                let post = self.post(ctx, false, None)?;
                self.log.push(None);
                return Ok(Item::Note(Note {
                    pitch,
                    drum,
                    accidental: None,
                    dur,
                    tremolo,
                    post: some_post(post),
                }));
            }
            _ if is_command(t, "skip") => {
                self.i += 1;
                if !self.at(is_length) {
                    return Err(Self::fail(ctx, || "\\skip without a duration".into()));
                }
                let raw = self.duration(ctx, false)?;
                let dur = self.dur(raw);
                self.find("L1.syntax", "\\skip instead of s".to_string());
                self.log.push(None);
                return Ok(Item::Skip(Spacing { dur, post: None }));
            }
            _ if is_chord_open(t) => return self.chord(ctx),
            Kind::ChordRepeat => return self.q(ctx),
            Kind::BarCheck => {
                self.i += 1;
                return Ok(Item::Barcheck(Bare {}));
            }
            Kind::BraceOpen => {
                if ctx == Ctx::Bar {
                    return Err(Fail::Level3("nested { } inside a bar".to_string()));
                }
                self.i += 1;
                let items = self.items(ctx, closes_braces)?;
                self.take()?;
                return Ok(Item::Seq(Group { items }));
            }
            // `<<` in drum or chord music only in export mode.
            Kind::SimOpen if !is_mode_sim(t) || self.extended(ctx) => return self.sim(ctx),
            _ if is_command(t, "clef") => {
                self.i += 1;
                let value = match self.cur() {
                    Some(v) if v.kind == Kind::String => {
                        self.i += 1;
                        unquote(&v.text)
                    }
                    // `\clef treble_8`, `\clef G2`: the name runs up to the next space.
                    Some(v) if v.kind == Kind::Word => {
                        let start = self.i;
                        self.i += 1;
                        while self.cur().is_some_and(|n| {
                            !n.space
                                && matches!(
                                    n.kind,
                                    Kind::Word
                                        | Kind::Number
                                        | Kind::Direction
                                        | Kind::Script
                                        | Kind::Slur
                                        | Kind::Bracket
                                )
                        }) {
                            self.i += 1;
                        }
                        self.join(start)
                    }
                    _ => return Err(Self::fail(ctx, || "\\clef without a clef name".into())),
                };
                return Ok(Item::Clef(Clef { value }));
            }
            _ if is_command(t, "key") => return self.key(ctx),
            _ if is_command(t, "transposition") => {
                self.i += 1;
                if !self.at(is_pitch_head) {
                    return Err(Self::fail(ctx, || "\\transposition without a pitch".into()));
                }
                let raw = self.pitch_tokens(ctx)?;
                let pitch = self.pitch(raw);
                return Ok(Item::Transposition(Transposition { pitch }));
            }
            _ => {}
        }
        let command = t.kind == Kind::Command;
        if command && pitch_args(name).is_some() {
            if ctx == Ctx::Bar {
                return Err(Fail::Level3(format!("{x} changes pitches")));
            }
            if self.export.is_some() && matches!(name, "relative" | "fixed" | "absolute") {
                return self.octave_music(name);
            }
            return Ok(self.pitch_function());
        }
        if command && x == "\\time" {
            return self.time(ctx);
        }
        if command && x == "\\tempo" {
            return self.tempo(ctx);
        }
        if command && x == "\\partial" {
            self.i += 1;
            if !self.at(is_length) {
                return Err(Self::fail(ctx, || "\\partial without a duration".into()));
            }
            let raw = self.duration(ctx, false)?;
            let dur = self.dur(raw);
            return Ok(Item::Partial(Partial { dur }));
        }
        if command && x == "\\bar" {
            self.i += 1;
            let v = match self.cur() {
                Some(v) if v.kind == Kind::String => v,
                _ => return Err(Self::fail(ctx, || "\\bar without a bar-line string".into())),
            };
            self.i += 1;
            return Ok(Item::Barline(Barline {
                value: unquote(&v.text),
            }));
        }
        if command && x == "\\ottava" {
            self.i += 1;
            let value = match self.cur() {
                Some(v) if v.kind == Kind::Scheme => scheme_int(&v.text),
                _ => None,
            };
            let Some(value) = value else {
                return Err(Self::fail(ctx, || "\\ottava without a number".into()));
            };
            self.i += 1;
            let value = value.unwrap_or_else(|_| {
                self.spoil();
                0
            });
            return Ok(Item::Ottava(Ottava { value }));
        }
        if command && x == "\\change" {
            self.i += 1;
            let context = match self.cur() {
                Some(c) if c.is(Class::ContextName) => c,
                _ => return Err(Self::fail(ctx, || "\\change without a context".into())),
            };
            self.i += 1;
            if !self.at_kind(Kind::Equals) {
                return Err(Self::fail(ctx, || "\\change without '='".into()));
            }
            self.i += 1;
            let v = self.take()?;
            return Ok(Item::Change(Change {
                context: context.text.clone(),
                to: unquote(&v.text),
            }));
        }
        if command && x == "\\mark" && self.peek(1).is_some_and(|t| t.text == "\\default") {
            self.i += 2;
            return Ok(Item::Mark(Mark { value: MarkDefault }));
        }
        if command && (x == "\\tuplet" || x == "\\times") {
            return self.tuplet(ctx);
        }
        if command
            && matches!(
                x,
                "\\grace" | "\\acciaccatura" | "\\appoggiatura" | "\\slashedGrace"
            )
        {
            return self.grace(ctx);
        }
        if command && x == "\\afterGrace" {
            return self.after_grace(ctx);
        }
        if command && x == "\\repeat" {
            if ctx == Ctx::Bar {
                return self.bar_tremolo();
            }
            return self.repeat();
        }
        if command && (x == "\\new" || x == "\\context") {
            if ctx == Ctx::Bar {
                return Err(Fail::Level3(format!("{x} inside a bar")));
            }
            return self.context();
        }
        if t.kind == Kind::Reference {
            return self.reference(ctx);
        }
        match Mode::entered_by(x) {
            Some(Mode::Lyric) => {
                if ctx == Ctx::Bar {
                    return Err(Fail::Level3(format!("{x} inside a bar")));
                }
                return self.lyric_mode();
            }
            Some(Mode::Note | Mode::Chord | Mode::Drum | Mode::Figure) => {
                if ctx == Ctx::Bar {
                    return Err(Fail::Level3(format!("{x} inside a bar")));
                }
                return self.mode(x);
            }
            _ => {}
        }
        if is_override_head(t) || is_prefix(t) || x == "\\hide" {
            let (kind, lily) = self.override_(ctx)?;
            return Ok(Item::Verbatim(Verbatim { kind, lily }));
        }
        if command && x == "\\after" {
            return self.after(ctx);
        }
        if command && self.export.is_some() {
            if let Some((v, used)) = self.voicing_head() {
                return self.voicing_music(ctx, v, used);
            }
        }
        // `\=1(` and the other backslash marks: the editor's model has none.
        if is_backslash_mark(t) {
            return Err(Self::fail(ctx, || "unsupported token \\".into()));
        }
        if is_plain_command(t) {
            if is_level3_function(name) && ctx == Ctx::Bar {
                return Err(Fail::Level3(format!("{x} cannot be interpreted")));
            }
            if is_post_command(name) {
                return Err(Self::fail(ctx, || format!("unattached post-event {x}")));
            }
            return self.command(ctx);
        }
        if is_post_token(t) || t.kind == Kind::Direction {
            return Err(Self::fail(ctx, || format!("unattached post-event {x}")));
        }
        match t.kind {
            Kind::Markup | Kind::String | Kind::Scheme => {
                if ctx == Ctx::Bar {
                    let what = match t.kind {
                        Kind::Markup => "Markup",
                        Kind::String => "String",
                        _ => "Scheme",
                    };
                    return Err(Fail::Level3(format!("{what} value inside a bar")));
                }
                self.i += 1;
                Ok(Item::Verbatim(Verbatim {
                    kind: "value".to_string(),
                    lily: x.to_string(),
                }))
            }
            _ => Err(Self::fail(ctx, || format!("unsupported token {x}"))),
        }
    }

    /// `\repeat tremolo n { }` inside a bar: count times the braced music.
    fn bar_tremolo(&mut self) -> R<Item> {
        if self.peek(1).is_none_or(|t| t.text != "tremolo") {
            return Err(Fail::Level3("\\repeat inside a bar".to_string()));
        }
        self.i += 2;
        if !self.at(is_integer) {
            return Err(Fail::Level3("\\repeat tremolo without a count".to_string()));
        }
        let count_text = &self.take()?.text;
        let count = self.int::<i64>(count_text)?;
        if !self.at_kind(Kind::BraceOpen) {
            return Err(Fail::Level3("\\repeat tremolo without { }".to_string()));
        }
        self.i += 1;
        let items = self.items(Ctx::Bar, closes_braces)?;
        self.take()?;
        Ok(Item::Repeat(Repeat {
            kind: "tremolo".to_string(),
            count: Some(count),
            music: Box::new(Item::Seq(Group { items })),
            alternatives: None,
        }))
    }

    // ---- events -------------------------------------------------------------------------------------

    pub(super) fn pitch_tokens(&mut self, ctx: Ctx) -> R<RawPitch> {
        let t = self.take()?;
        let named = match self.names {
            crate::NoteNames::English => pitch_name(&t.text),
            names => names
                .pitch(&t.text)
                .map(|(step, halves)| (step, halves, true)),
        };
        let Some((step, halves, canonical)) = named else {
            return Err(Self::fail(ctx, || format!("unknown note name {}", t.text)));
        };
        if !canonical {
            self.find("L1.syntax", format!("note name spelled {}", t.text));
        }
        let mut octave: i64 = 3;
        while self.at_kind(Kind::Octave) && self.glued() {
            let marks = &self.take()?.text;
            let up = marks.matches('\'').count() as i64;
            let down = marks.matches(',').count() as i64;
            octave += up - down;
        }
        Ok(RawPitch {
            step,
            alter: Alter::from_halves(halves).expect("table alteration"),
            octave: Some(octave),
        })
    }

    /// Explicit duration at the cursor, or the inherited default (a finding).
    pub(super) fn duration(&mut self, ctx: Ctx, set_default: bool) -> R<RawDur> {
        if !self.at(is_length) {
            self.find("L1.duration", String::new());
            return Ok(self.default_dur);
        }
        let t = self.take()?;
        let Some(base) = parse_length(&t.text) else {
            return Err(Self::fail(ctx, || {
                format!("unsupported duration {}", t.text)
            }));
        };
        let mut d = RawDur {
            base,
            dots: 0,
            scale: None,
        };
        while self.at_kind(Kind::Dot) && self.glued() {
            self.i += 1;
            d.dots += 1;
        }
        if self.at_kind(Kind::Scale) && self.glued() {
            let mut scale = scale_of(&self.take()?.text);
            while self.at_kind(Kind::Scale) && self.glued() {
                let extra = scale_of(&self.take()?.text);
                scale = mul_scale(scale, extra)?;
            }
            d.scale = Some(scale);
        }
        if set_default {
            self.default_dur = d;
        }
        Ok(d)
    }

    fn note(&mut self, ctx: Ctx) -> R<Item> {
        let t = self.cur().expect("note token");
        let pos = t.start;
        let mut pitch = None;
        let mut drum = None;
        let mut acc = None;
        if is_drum_head(t) {
            self.i += 1;
            drum = Some(t.text.clone());
        } else {
            let mut raw = self.pitch_tokens(ctx)?;
            raw = self.place(raw);
            if self.at_kind(Kind::Accidental) && self.glued() {
                acc = Some(accidental(&self.take()?.text));
            }
            if self.at_kind(Kind::OctaveCheck) {
                raw = self.octave_check(ctx, raw)?;
            }
            pitch = Some(raw);
        }
        let raw = self.duration(ctx, true)?;
        let tremolo = self.tremolo()?;
        if self.at_command("rest") {
            self.i += 1;
            // A drum note has no pitch to place the rest at.
            let Some(position) = pitch else {
                return hard(Category::Malformed);
            };
            let position = self.pitch(position);
            let dur = self.dur(raw);
            let post = self.post(ctx, false, None)?;
            self.log.push(Some(pos));
            return Ok(Item::Rest(Rest {
                dur,
                position: Some(position),
                post: some_post(post),
            }));
        }
        // A bare duration repeats this note (not a pitched rest).
        self.last_note = match (pitch, &drum) {
            (Some(p), _) => Some(LastNote::Pitch(p)),
            (None, Some(d)) => Some(LastNote::Drum(d.clone())),
            (None, None) => None,
        };
        let pitch = pitch.map(|p| self.pitch(p));
        let dur = self.dur(raw);
        let post = self.post(ctx, false, None)?;
        self.log.push(Some(pos));
        Ok(Item::Note(Note {
            pitch,
            drum,
            accidental: acc,
            dur,
            tremolo,
            post: some_post(post),
        }))
    }

    fn tremolo(&mut self) -> R<Option<u32>> {
        if !(self.at_kind(Kind::Colon) && self.glued()) {
            return Ok(None);
        }
        self.i += 1;
        if self.at(is_integer) && self.glued() {
            let text = &self.take()?.text;
            return Ok(Some(self.int::<u32>(text)?));
        }
        Ok(Some(0))
    }

    fn rest(&mut self, ctx: Ctx) -> R<Item> {
        let t = self.take()?;
        let kind = match t.text.as_str() {
            "r" | "R" | "s" => t.text.as_str(),
            _ => return Err(Self::fail(ctx, || format!("unknown rest {}", t.text))),
        };
        let raw = self.duration(ctx, true)?;
        let dur = self.dur(raw);
        self.log.push(Some(t.start));
        let post = some_post(self.post(ctx, false, None)?);
        Ok(match kind {
            "r" => Item::Rest(Rest {
                dur,
                position: None,
                post,
            }),
            "R" => Item::Mrest(Spacing { dur, post }),
            _ => Item::Skip(Spacing { dur, post }),
        })
    }

    fn chord(&mut self, ctx: Ctx) -> R<Item> {
        self.i += 1;
        // `<>` takes no time in LilyPond, which a model chord cannot say. Export mode reads it
        // in free context (`Parser::fold_empty_chords`); elsewhere it is not read.
        if self.at_kind(Kind::AngleClose) && !self.extended(ctx) {
            return Err(Self::fail(ctx, || "empty chord <>".into()));
        }
        let mut notes = Vec::new();
        let mut heads = Vec::new();
        let mut first_pos = None;
        let mut first_pitch = None;
        while !self.at_kind(Kind::AngleClose) {
            if self.cur().is_none() {
                return hard(Category::Unterminated);
            }
            let mut pre = Vec::new();
            while let Some(t) = self.cur() {
                if is_command(t, "parenthesize") {
                    self.i += 1;
                    pre.push(t.text.clone());
                } else if is_prefix(t)
                    || (t.kind == Kind::Command
                        && matches!(t.name(), "tweak" | "omit" | "override" | "set"))
                {
                    pre.push(self.override_(ctx)?.1);
                } else {
                    break;
                }
            }
            let Some(t) = self.cur() else {
                return hard(Category::Malformed);
            };
            let head_pos = t.start;
            let mut note = ChordNote {
                pitch: None,
                drum: None,
                accidental: None,
                pre: None,
                post: None,
            };
            match t {
                _ if is_drum_head(t) => {
                    self.i += 1;
                    heads.push(ChordHead::Drum(t.text.clone()));
                    note.drum = Some(t.text.clone());
                }
                _ if is_pitch_head(t) => {
                    let mut raw = self.pitch_tokens(ctx)?;
                    raw = self.place(raw);
                    if self.at_kind(Kind::Accidental) && self.glued() {
                        note.accidental = Some(accidental(&self.take()?.text));
                    }
                    if self.at_kind(Kind::OctaveCheck) {
                        raw = self.octave_check(ctx, raw)?;
                    }
                    first_pitch.get_or_insert(raw);
                    heads.push(ChordHead::Pitch(raw));
                    note.pitch = Some(self.pitch(raw));
                }
                _ => {
                    return Err(Self::fail(ctx, || {
                        format!("unsupported token {} inside a chord", t.text)
                    }))
                }
            }
            if !pre.is_empty() {
                note.pre = Some(pre);
            }
            note.post = some_post(self.post(ctx, true, None)?);
            self.log.push(Some(head_pos));
            first_pos.get_or_insert(head_pos);
            notes.push(note);
        }
        self.i += 1;
        // Inside \relative the chord's first note is the next reference.
        if let Some(p) = first_pitch {
            self.follow(p);
        }
        let raw = self.duration(ctx, true)?;
        let dur = self.dur(raw);
        let tremolo = self.tremolo()?;
        let post = some_post(self.post(ctx, false, None)?);
        self.log.push(first_pos);
        // LilyPond's `q` and bare durations repeat a chord with notes.
        if !heads.is_empty() {
            self.set_last_chord(heads);
        }
        Ok(Item::Chord(Chord {
            notes,
            dur,
            tremolo,
            post,
        }))
    }

    fn q(&mut self, ctx: Ctx) -> R<Item> {
        self.i += 1;
        let Some(heads) = self.last_chord.clone() else {
            self.unresolved("q");
            return Err(Self::fail(ctx, || {
                "q without a preceding chord in the same bar".into()
            }));
        };
        self.find("L1.q", String::new());
        self.last_note = Some(LastNote::Chord(heads.clone()));
        self.repeat_chord(ctx, heads)
    }

    /// The chord a later `q` or bare duration repeats.
    pub(super) fn set_last_chord(&mut self, heads: Vec<ChordHead>) {
        let heads = self.voiced(heads);
        self.last_note = Some(LastNote::Chord(heads.clone()));
        self.last_chord = Some(heads);
    }

    /// Export mode: counts a bare duration or `q` with nothing to repeat (`what`: `duration`
    /// or `q`). Where that music stays verbatim text in a sequence, `Parser::items` adds the
    /// finding `L1.unresolved`: nothing in it says what LilyPond repeats there (that depends
    /// on the music played before it). A top-level value read as text (`x = 1/2`) is none.
    fn unresolved(&mut self, what: &'static str) {
        if let Some(e) = &mut self.export {
            e.unresolved += 1;
            e.last_unresolved = what;
        }
    }

    /// A chord again with the duration and post-events at the cursor: after `q`, or a bare
    /// duration after a chord (LilyPond repeats it, also after a rest). Inside `\relative`
    /// it keeps the reference pitch (LilyPond 2.26 fills it in after `\relative`).
    fn repeat_chord(&mut self, ctx: Ctx, heads: Vec<ChordHead>) -> R<Item> {
        let mut notes = Vec::with_capacity(heads.len());
        for head in heads {
            let mut note = ChordNote {
                pitch: None,
                drum: None,
                accidental: None,
                pre: None,
                post: None,
            };
            match head {
                ChordHead::Pitch(p) => note.pitch = Some(self.pitch(p)),
                ChordHead::Drum(d) => note.drum = Some(d),
            }
            self.log.push(None);
            notes.push(note);
        }
        let raw = self.duration(ctx, true)?;
        let dur = self.dur(raw);
        let tremolo = self.tremolo()?;
        let post = some_post(self.post(ctx, false, None)?);
        self.log.push(None);
        Ok(self.unvoiced(Item::Chord(Chord {
            notes,
            dur,
            tremolo,
            post,
        })))
    }

    // ---- post-events ---------------------------------------------------------------------------------

    pub(super) fn post(&mut self, ctx: Ctx, in_chord: bool, limit: Option<usize>) -> R<Vec<Post>> {
        self.enter()?;
        let post = self.post_inner(ctx, in_chord, limit);
        self.leave();
        post
    }

    fn post_inner(&mut self, ctx: Ctx, in_chord: bool, limit: Option<usize>) -> R<Vec<Post>> {
        let mut post = Vec::new();
        while limit.is_none_or(|l| post.len() < l) {
            let Some(t) = self.cur() else {
                return Ok(post);
            };
            let x = t.text.as_str();
            let name = after_first(x);
            match t.kind {
                Kind::Tie => {
                    self.i += 1;
                    post.push(Post::Tie { dir: None });
                }
                Kind::Slur => {
                    self.i += 1;
                    post.push(slur(x, None)?);
                }
                Kind::Bracket => {
                    self.i += 1;
                    let value = match x {
                        "[" => BeamSide::Open,
                        "]" => BeamSide::Close,
                        _ => return hard(Category::Unrepresentable),
                    };
                    post.push(Post::Beam { value });
                }
                _ if is_dynamic(t) => {
                    self.i += 1;
                    post.push(dynamic(name));
                }
                _ if is_articulation(t) => {
                    self.i += 1;
                    if let Some(abbr) = crate::vocab::abbreviation_for(name) {
                        self.find("L1.syntax", format!("\\{name} instead of -{abbr}"));
                    }
                    post.push(Post::Articulation {
                        name: name.to_string(),
                        dir: None,
                    });
                }
                Kind::Command if is_post_command(name) => {
                    self.i += 1;
                    post.push(Post::Command {
                        name: name.to_string(),
                        dir: None,
                    });
                }
                // `c4\finger "4-5"`, a post-event function with its argument.
                Kind::Command if self.post_function_at() => {
                    let start = self.i;
                    self.i += 2;
                    post.push(Post::Verbatim {
                        lily: self.join(start),
                    });
                }
                Kind::StringNumber => {
                    self.i += 1;
                    let value = self.int::<i64>(name)?;
                    post.push(Post::StringNumber { value });
                }
                _ if is_command(t, "parenthesize") && !in_chord => {
                    // \parenthesize before a post-event parenthesizes that post-event.
                    let start = self.i;
                    let poison = self.poison;
                    self.i += 1;
                    if self.post(ctx, in_chord, Some(1))?.is_empty() {
                        self.i = start;
                        return Ok(post);
                    }
                    self.poison = poison;
                    post.push(Post::Verbatim {
                        lily: self.join(start),
                    });
                }
                Kind::Direction => post.push(self.directed(ctx)?),
                // `\=1(`, `\="a"(`: a slur with a spanner id. Export mode reads it as the
                // post-event it is; the editor's model has none.
                Kind::Command if x == "\\=" && self.extended(ctx) && self.spanner_id_at() => {
                    let start = self.i;
                    self.i += 3;
                    post.push(Post::Verbatim {
                        lily: self.join(start),
                    });
                }
                // Export mode: `c4\ped` where `ped = _\markup { .. }` (a variable may also
                // shadow a built-in command, such as `\pes`).
                Kind::Reference | Kind::Command
                    if self.extended(ctx)
                        && self
                            .export
                            .as_ref()
                            .is_some_and(|e| e.post_vars.contains(name)) =>
                {
                    self.i += 1;
                    post.push(Post::Verbatim {
                        lily: x.to_string(),
                    });
                }
                _ => return Ok(post),
            }
        }
        Ok(post)
    }

    pub(super) fn directed(&mut self, ctx: Ctx) -> R<Post> {
        self.enter()?;
        let post = self.directed_inner(ctx);
        self.leave();
        post
    }

    fn directed_inner(&mut self, ctx: Ctx) -> R<Post> {
        let start = self.i;
        let d = self.take()?.text.as_str();
        let Some(t) = self.cur() else {
            return Err(Self::fail(ctx, || "direction at end of input".into()));
        };
        let x = t.text.as_str();
        let name = after_first(x);
        let dir = match d {
            "^" => Some(Dir::Up),
            "_" => Some(Dir::Down),
            _ => None,
        };
        let post = match t.kind {
            Kind::Script => {
                self.i += 1;
                let Some(name) = abbreviation(x) else {
                    return hard(Category::Malformed);
                };
                Post::Articulation {
                    name: name.to_string(),
                    dir,
                }
            }
            // `c4-|`: `|` names no script.
            Kind::BarCheck => return hard(Category::Malformed),
            Kind::Number => {
                self.i += 1;
                let value = if is_digits(x) {
                    FingeringValue::Number(self.int::<i64>(x)?)
                } else {
                    FingeringValue::Text(x.to_string())
                };
                Post::Fingering { value, dir }
            }
            _ if is_dynamic(t) => {
                self.i += 1;
                match dynamic(name) {
                    Post::Hairpin { value, .. } => Post::Hairpin { value, dir },
                    Post::Dynamic { value, .. } => Post::Dynamic { value, dir },
                    _ => unreachable!("dynamic() makes dynamics"),
                }
            }
            _ if is_articulation(t) => {
                self.i += 1;
                Post::Articulation {
                    name: name.to_string(),
                    dir,
                }
            }
            Kind::Command if is_post_command(name) => {
                self.i += 1;
                Post::Command {
                    name: name.to_string(),
                    dir,
                }
            }
            Kind::String => {
                self.i += 1;
                Post::Text {
                    text: unquote(x),
                    dir,
                }
            }
            Kind::Markup => {
                self.i += 1;
                Post::Markup {
                    lily: x.to_string(),
                    dir,
                }
            }
            Kind::Tie => {
                self.i += 1;
                Post::Tie { dir }
            }
            Kind::Slur => {
                self.i += 1;
                slur(x, dir)?
            }
            _ if is_command(t, "tweak") => {
                self.override_(ctx)?;
                if self.at_kind(Kind::Direction) {
                    let poison = self.poison;
                    self.directed(ctx)?;
                    self.poison = poison;
                } else if self.at(is_post_token) {
                    self.i += 1;
                }
                return Ok(Post::Verbatim {
                    lily: self.join(start),
                });
            }
            Kind::Command if self.post_function_at() => {
                self.i += 2;
                Post::Verbatim {
                    lily: self.join(start),
                }
            }
            // Export mode: `^\fingerVar`, a variable holding a markup or post-event.
            Kind::Reference if self.extended(ctx) => {
                self.i += 1;
                Post::Verbatim {
                    lily: self.join(start),
                }
            }
            _ => {
                return Err(Self::fail(ctx, || format!("unsupported post-event {d}{x}")));
            }
        };
        Ok(post)
    }

    // ---- commands with fixed arguments ----------------------------------------------------------

    fn key(&mut self, ctx: Ctx) -> R<Item> {
        self.i += 1;
        if !self.at(is_pitch_head) {
            return Err(Self::fail(ctx, || "\\key without a tonic".into()));
        }
        let raw = self.pitch_tokens(ctx)?;
        if !self.at(|t| t.is(Class::KeyMode)) {
            return Err(Self::fail(ctx, || "\\key without a mode".into()));
        }
        let mode = after_first(&self.take()?.text).to_string();
        let tonic = self.pitch(RawPitch {
            octave: None,
            ..raw
        });
        Ok(Item::Key(Key { tonic, mode }))
    }

    pub(super) fn time(&mut self, ctx: Ctx) -> R<Item> {
        let start = self.i;
        self.i += 1;
        if self.at_kind(Kind::Fraction) {
            let value = self.take()?.text.clone();
            return Ok(Item::Time(Time { value }));
        }
        // Beat-structure form (\time 2,2,3 7/8): kept verbatim up to the fraction.
        while let Some(t) = self.cur() {
            if t.kind == Kind::Fraction {
                break;
            }
            if t.nl || is_open(t) || is_close(t) {
                return Err(Self::fail(ctx, || "unsupported \\time form".into()));
            }
            self.i += 1;
        }
        self.take()?;
        Ok(Item::Verbatim(Verbatim {
            kind: "time".to_string(),
            lily: self.join(start),
        }))
    }

    fn tempo(&mut self, ctx: Ctx) -> R<Item> {
        self.i += 1;
        let mut tempo = Tempo {
            text: None,
            text_lily: None,
            unit: None,
            bpm: None,
        };
        match self.cur() {
            Some(t) if t.kind == Kind::String => {
                self.i += 1;
                tempo.text = Some(unquote(&t.text));
            }
            Some(t) if t.kind == Kind::Markup => {
                self.i += 1;
                tempo.text_lily = Some(t.text.clone());
            }
            _ => {}
        }
        if self.at(is_length) {
            let raw = self.duration(ctx, false)?;
            tempo.unit = Some(self.dur(raw));
            if !self.at_kind(Kind::Equals) {
                return Err(Self::fail(ctx, || "\\tempo without '='".into()));
            }
            self.i += 1;
            if !self.at(is_integer) {
                return Err(Self::fail(ctx, || "\\tempo without a number".into()));
            }
            let lo_text = &self.take()?.text;
            let lo = self.int::<i64>(lo_text)?;
            let mut bpm = vec![lo];
            // `60-70`: a range.
            if self.at(|t| t.kind == Kind::Sign && t.text == "-") {
                self.i += 1;
                let hi_text = &self.take()?.text;
                bpm.push(self.int::<i64>(hi_text)?);
            }
            tempo.bpm = Bpm::new(bpm);
        }
        if tempo.text.is_none() && tempo.text_lily.is_none() && tempo.unit.is_none() {
            return Err(Self::fail(ctx, || "empty \\tempo".into()));
        }
        Ok(Item::Tempo(tempo))
    }

    fn fraction(&mut self, text: &str) -> R<[std::num::NonZeroU32; 2]> {
        let Some((a, b)) = text.split_once('/') else {
            return hard(Category::Malformed);
        };
        let a = self.int::<u32>(a)?;
        let b = self.int::<u32>(b)?;
        match (std::num::NonZeroU32::new(a), std::num::NonZeroU32::new(b)) {
            (Some(a), Some(b)) => Ok([a, b]),
            _ => {
                self.spoil();
                Ok([std::num::NonZeroU32::MIN; 2])
            }
        }
    }

    fn tuplet(&mut self, ctx: Ctx) -> R<Item> {
        let t = self.take()?;
        self.hoist_comments(ctx);
        if !self.at_kind(Kind::Fraction) {
            return Err(Self::fail(ctx, || format!("{} without a fraction", t.text)));
        }
        let fraction = &self.take()?.text;
        let [a, b] = self.fraction(fraction)?;
        let ratio = if t.text == "\\times" {
            self.find("L1.syntax", "\\times instead of \\tuplet".to_string());
            [b, a]
        } else {
            [a, b]
        };
        let mut span = None;
        self.hoist_comments(ctx);
        if self.at(is_length) {
            let raw = self.duration(ctx, false)?;
            span = Some(self.dur(raw));
        }
        self.hoist_comments(ctx);
        if !self.at_kind(Kind::BraceOpen) {
            return Err(Self::fail(ctx, || "tuplet without { }".into()));
        }
        self.i += 1;
        let items = self.items(ctx, closes_braces)?;
        self.take()?;
        let post = some_post(self.post(ctx, false, None)?);
        Ok(Item::Tuplet(Tuplet {
            ratio,
            span,
            items,
            post,
        }))
    }

    fn grace(&mut self, ctx: Ctx) -> R<Item> {
        let t = self.take()?;
        let kind = match t.text.as_str() {
            "\\grace" => GraceKind::Grace,
            "\\acciaccatura" => GraceKind::Acciaccatura,
            "\\appoggiatura" => GraceKind::Appoggiatura,
            _ => GraceKind::SlashedGrace,
        };
        self.hoist_comments(ctx);
        let (braced, items) = self.grace_music(ctx)?;
        Ok(Item::Grace(Grace {
            kind,
            braced,
            items,
        }))
    }

    /// `{ ... }`, or a single event (`braced: false`).
    fn grace_music(&mut self, ctx: Ctx) -> R<(Option<False>, Vec<Item>)> {
        if self.at_kind(Kind::BraceOpen) {
            self.i += 1;
            let items = self.items(ctx, closes_braces)?;
            self.take()?;
            Ok((None, items))
        } else {
            Ok((Some(False), vec![self.single_event(ctx)?]))
        }
    }

    fn single_event(&mut self, ctx: Ctx) -> R<Item> {
        let event = self.at(|t| {
            is_pitch_head(t) || is_drum_head(t) || is_chord_open(t) || t.kind == Kind::Rest
        });
        if !event {
            return Err(Self::fail(ctx, || "expected a note".into()));
        }
        self.item(ctx)
    }

    fn after_grace(&mut self, ctx: Ctx) -> R<Item> {
        self.i += 1;
        self.hoist_comments(ctx);
        let mut fraction = None;
        if self.at_kind(Kind::Fraction) {
            let text = &self.take()?.text;
            let (a, b) = text.split_once('/').unwrap_or((text, ""));
            fraction = Some([self.int::<i64>(a)?, self.int::<i64>(b)?]);
        } else if self.extended(ctx) && self.at_kind(Kind::Scheme) {
            // Export mode: `\afterGrace #(ly:make-moment 7/8) c1 { d16 }`.
            if let Some(f) = fraction_value(&self.toks[self.i].text) {
                self.i += 1;
                fraction = Some(f);
            }
        }
        self.hoist_comments(ctx);
        let main = if self.at_kind(Kind::BraceOpen) {
            self.i += 1;
            let items = self.items(ctx, closes_braces)?;
            self.take()?;
            Item::Seq(Group { items })
        } else {
            self.single_event(ctx)?
        };
        self.hoist_comments(ctx);
        let (braced, items) = self.grace_music(ctx)?;
        Ok(Item::AfterGrace(AfterGrace {
            fraction,
            main: Box::new(main),
            braced,
            items,
        }))
    }

    pub(super) fn sim(&mut self, ctx: Ctx) -> R<Item> {
        self.i += 1;
        let mut items = Vec::new();
        while !self.at_kind(Kind::SimClose) {
            let Some(t) = self.cur() else {
                return hard(Category::Unterminated);
            };
            if t.kind == Kind::VoiceSeparator {
                self.i += 1;
                items.push(Item::VoiceSep(Bare {}));
                continue;
            }
            if ctx == Ctx::Bar {
                if is_comment(t) {
                    self.i += 1;
                    items.push(Item::Comment(super::comment_item(t)));
                    continue;
                }
                if t.kind != Kind::BraceOpen {
                    return Err(Fail::Level3(
                        "<< >> in a bar holds more than { } voices".to_string(),
                    ));
                }
                self.i += 1;
                let sub = self.items(Ctx::Bar, closes_braces)?;
                self.take()?;
                items.push(Item::Seq(Group { items: sub }));
            } else {
                let sub = self.items(Ctx::Free, ends_voice)?;
                items.extend(sub);
            }
        }
        self.i += 1;
        Ok(Item::Sim(Group { items }))
    }

    // ---- level-2 constructs ---------------------------------------------------------------------------

    /// `\override`, `\set`, `\tweak` ... with explicit argument grammar: (kind, verbatim text).
    pub(super) fn override_(&mut self, ctx: Ctx) -> R<(String, String)> {
        let start = self.i;
        let mut prefixes: Vec<&str> = Vec::new();
        while let Some(t) = self.cur() {
            if !is_prefix(t) {
                break;
            }
            self.i += 1;
            prefixes.push(&t.text);
        }
        let Some(t) = self.cur() else {
            return Err(Self::fail(ctx, || {
                format!("dangling {}", prefixes.join(" "))
            }));
        };
        let head = t.text.as_str();
        if !(is_override_head(t) || head == "\\hide") {
            // \once before a plain command (\once \voiceOne) or a note.
            if is_plain_command(t) && !prefixes.is_empty() {
                self.i += 1;
                return Ok(("override".to_string(), self.join(start)));
            }
            return Err(Self::fail(ctx, || {
                format!("unsupported use of {}", prefixes.join(" "))
            }));
        }
        self.i += 1;
        let mut kind = verbatim_kind(head).to_string();
        self.path();
        if head == "\\override" || head == "\\set" {
            if !self.at_kind(Kind::Equals) {
                return Err(Self::fail(ctx, || format!("{head} without '='")));
            }
            self.i += 1;
            self.value(ctx)?;
        } else if head == "\\tweak" {
            self.value(ctx)?;
        }
        let text = self.join(start);
        if head == "\\set" || head == "\\unset" {
            let path = strip_set_head(&text);
            let path = trim_space(path.split('=').next().unwrap_or(""));
            kind = format!("set:{}", path.rsplit('.').next().unwrap_or(""));
        }
        Ok((kind, text))
    }

    /// A property path: glued name-like tokens (`Staff.TimeSignature.stencil`).
    fn path(&mut self) {
        if !self.at(is_name_part) {
            return;
        }
        self.i += 1;
        while self.cur().is_some_and(|t| is_name_part(t) && !t.space) {
            self.i += 1;
        }
    }

    fn value(&mut self, ctx: Ctx) -> R<()> {
        let Some(t) = self.cur() else {
            return Err(Self::fail(ctx, || "missing value".into()));
        };
        if is_open(t) {
            return Err(Self::fail(ctx, || "music value in an override".into()));
        }
        self.i += 1;
        // `2\mm`, `1.5`, `.5`, `-2`: a number with a glued unit, dot or digits; `2,2,3`: a
        // number list.
        loop {
            if self.cur().is_some_and(|t| {
                !t.space
                    && (matches!(t.kind, Kind::Number | Kind::Word | Kind::Dot)
                        || t.is(Class::Unit))
            }) {
                self.i += 1;
            } else if !self.comma_number() {
                break;
            }
        }
        Ok(())
    }

    /// At `,2` glued to a number: takes it as the next item of a number list.
    fn comma_number(&mut self) -> bool {
        let next = self.at_kind(Kind::Comma)
            && self.glued()
            && self
                .peek(1)
                .is_some_and(|n| n.kind == Kind::Number && !n.space);
        if next {
            self.i += 2;
        }
        next
    }

    /// Export mode: `\relative [p] music`, `\fixed p music` and `\absolute music` become
    /// `music` with absolute pitches. Variables the music refers to are not affected, as in
    /// LilyPond.
    fn octave_music(&mut self, name: &str) -> R<Item> {
        self.i += 1;
        self.hoist_comments(Ctx::Free);
        let mode = match name {
            "relative" if self.at(is_pitch_head) => {
                let mut raw = self.pitch_tokens(Ctx::Free)?;
                if self.at_kind(Kind::OctaveCheck) {
                    raw = self.octave_check(Ctx::Free, raw)?;
                }
                Some(Octaves::Relative(raw.step, raw.octave.unwrap_or(3)))
            }
            // Without a pitch the first note reads as absolute (LilyPond: relative to f).
            "relative" => Some(Octaves::Relative(Step::F, 3)),
            "fixed" => {
                if !self.at(is_pitch_head) {
                    return Err(Fail::Free);
                }
                let octave = self.pitch_tokens(Ctx::Free)?.octave.unwrap_or(3);
                Some(Octaves::Fixed(octave - 3))
            }
            _ => None,
        };
        self.hoist_comments(Ctx::Free);
        let outer = self.octaves;
        self.octaves = mode;
        let music = self.item(Ctx::Free);
        self.octaves = outer;
        music
    }

    /// `\=` with a spanner id and the slur or phrasing slur it names, written together. The id
    /// is a non-negative integer or a symbol, written as a string or `#'name`.
    fn spanner_id_at(&self) -> bool {
        let glued = |k: usize| self.peek(k).filter(|t| !t.space);
        let symbol = |name: &str| {
            !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'))
        };
        let id = glued(1).is_some_and(|t| match t.kind {
            Kind::Number => is_digits(&t.text),
            Kind::String => t
                .text
                .strip_prefix('"')
                .and_then(|r| r.strip_suffix('"'))
                .is_some_and(symbol),
            Kind::Scheme => t.text.strip_prefix("#'").is_some_and(symbol),
            _ => false,
        });
        self.at_command("=") && id && glued(2).is_some_and(|t| t.kind == Kind::Slur)
    }

    /// At `\finger "4-5"` or `\rightHandFinger #2`: a post-event function and its argument.
    /// LilyPond reads a number there as the argument (`c''2\finger 2`, `\finger 16`); with dots
    /// or a scale (`\finger 2.`) LilyPond refuses the file.
    fn post_function_at(&self) -> bool {
        self.cur()
            .is_some_and(|t| matches!(t.text.as_str(), "\\finger" | "\\rightHandFinger"))
            && self.peek(1).is_some_and(|a| match a.kind {
                Kind::String | Kind::Markup | Kind::Scheme => true,
                Kind::Number => {
                    !is_digits(&a.text)
                        || self
                            .peek(2)
                            .is_none_or(|n| n.space || !matches!(n.kind, Kind::Dot | Kind::Scale))
                }
                _ => false,
            })
    }

    /// Export mode outside bars: a construct the editor's parser leaves as text. Inside a bar
    /// such a construct keeps the bar text-only, as for the editor; the export parse then
    /// reads the bar's music in free context.
    fn extended(&self, ctx: Ctx) -> bool {
        self.export.is_some() && ctx == Ctx::Free
    }

    /// `c'='` (export mode): inside `\relative` LilyPond corrects the note to the octave the
    /// check names; elsewhere the check changes nothing.
    fn octave_check(&mut self, ctx: Ctx, raw: RawPitch) -> R<RawPitch> {
        if !self.extended(ctx) {
            return Err(Self::fail(ctx, || "octave check".into()));
        }
        // `=` and the octave marks after it, also spaced (`d=' '` checks two).
        self.i += 1;
        let mut marks: i64 = 0;
        while self.at_kind(Kind::Octave) {
            let text = &self.take()?.text;
            marks += text.matches('\'').count() as i64 - text.matches(',').count() as i64;
        }
        if !matches!(self.octaves, Some(Octaves::Relative(..))) {
            return Ok(raw);
        }
        let checked = RawPitch {
            octave: Some(3 + marks),
            ..raw
        };
        self.follow(checked);
        Ok(checked)
    }

    /// `\relative c'`, `\transpose c d`, `\fixed c'`: the pitch arguments stay verbatim with
    /// the command; the music argument follows as its own item.
    fn pitch_function(&mut self) -> Item {
        let start = self.i;
        let t = &self.toks[self.i];
        self.i += 1;
        let wanted = pitch_args(after_first(&t.text)).unwrap_or(1);
        let mut got = 0;
        while got < wanted && self.at(is_pitch_head) {
            self.i += 1;
            while self.cur().is_some_and(|t| {
                !t.space
                    && (matches!(t.kind, Kind::Octave | Kind::OctaveCheck)
                        || (t.kind == Kind::Accidental && t.text == "!"))
            }) {
                self.i += 1;
            }
            got += 1;
        }
        self.find("L1.absolute", t.text.clone());
        Item::Verbatim(Verbatim {
            kind: "pitch_function".to_string(),
            lily: self.join(start),
        })
    }

    fn after(&mut self, ctx: Ctx) -> R<Item> {
        let start = self.i;
        self.i += 1;
        if !self.at(is_length) {
            return Err(Self::fail(ctx, || "\\after without a duration".into()));
        }
        self.duration(ctx, false)?;
        if self.at_command("parenthesize") {
            self.i += 1;
        }
        if self.at_kind(Kind::Direction) {
            let poison = self.poison;
            self.directed(ctx)?;
            self.poison = poison;
        } else if self.at(|t| {
            is_dynamic(t)
                || is_articulation(t)
                || (t.kind == Kind::Command && is_post_command(t.name()))
        }) {
            self.i += 1;
        } else {
            return Err(Self::fail(ctx, || "\\after without a post-event".into()));
        }
        Ok(Item::Verbatim(Verbatim {
            kind: "after".to_string(),
            lily: self.join(start),
        }))
    }

    /// A plain `\command`: typed when argument-free, verbatim with its arguments otherwise.
    fn command(&mut self, ctx: Ctx) -> R<Item> {
        let start = self.i;
        let t = &self.toks[self.i];
        let function = self.post_function_at();
        self.i += 1;
        let name = after_first(&t.text);
        // `\finger 2` with no event before it: the number is its argument, as after one.
        if function && !self.at(is_arg) {
            self.i += 1;
            return Ok(Item::Verbatim(Verbatim {
                kind: nav_kind(name),
                lily: self.join(start),
            }));
        }
        if is_nav_one_arg(name)
            && self.cur().is_some_and(|a| {
                is_arg(a) || matches!(a.kind, Kind::Number | Kind::Duration) || is_plain_command(a)
            })
        {
            let number = self.at_kind(Kind::Number);
            self.i += 1;
            // `\volta 1,2`: a number list is one argument.
            while number && self.comma_number() {}
            return Ok(Item::Verbatim(Verbatim {
                kind: nav_kind(name),
                lily: self.join(start),
            }));
        }
        let mut args = false;
        while self.at(is_arg) {
            self.i += 1;
            args = true;
        }
        if args {
            return Ok(Item::Verbatim(Verbatim {
                kind: nav_kind(name),
                lily: self.join(start),
            }));
        }
        if ctx == Ctx::Bar
            && self.at(is_open)
            && !is_layout_command(name)
            && !is_musical_command(name)
        {
            return Err(Fail::Level3(format!(
                "music function {} with a music argument",
                t.text
            )));
        }
        Ok(Item::Command(Command {
            name: name.to_string(),
        }))
    }
}

/// `(` `)` are a slur's sides, `\(` `\)` a phrasing slur's.
fn slur(text: &str, dir: Option<Dir>) -> R<Post> {
    Ok(match text.strip_prefix('\\') {
        Some(side) => Post::PhrasingSlur {
            value: slur_side(side)?,
            dir,
        },
        None => Post::Slur {
            value: slur_side(text)?,
            dir,
        },
    })
}

fn slur_side(text: &str) -> R<SlurSide> {
    match text {
        "(" => Ok(SlurSide::Open),
        ")" => Ok(SlurSide::Close),
        _ => hard(Category::Unrepresentable),
    }
}

/// Drops everything up to and including the first `\set` or `\unset` (also spelled `\uset`
/// or `\nset`) on the first line, and the whitespace after it; `text` stays whole if there is
/// none.
fn strip_set_head(text: &str) -> &str {
    for (p, c) in text.char_indices() {
        if c == '\n' {
            break;
        }
        if c != '\\' {
            continue;
        }
        let rest = &text[p + 1..];
        for skip in ["un", "u", "n", ""] {
            let Some(after) = rest.strip_prefix(skip).and_then(|r| r.strip_prefix("set")) else {
                continue;
            };
            let trimmed = after.trim_start_matches(is_space);
            if trimmed.len() < after.len() {
                return trimmed;
            }
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_heads_pitch_names_and_fractions() {
        assert_eq!(strip_set_head("\\set Staff.x = #1"), "Staff.x = #1");
        assert_eq!(strip_set_head("\\once \\unset Score.y"), "Score.y");
        assert_eq!(strip_set_head("\\set#1"), "\\set#1");
        assert_eq!(pitch_name("cis"), None);
        assert_eq!(pitch_name("csharp"), Some((Step::C, 2, false)));
        assert_eq!(pitch_name("etqf"), Some((Step::E, -3, true)));
        assert_eq!(fraction_value("1/2"), Some([1, 2]));
        assert_eq!(fraction_value("#(cons 15 16)"), Some([15, 16]));
        assert_eq!(fraction_value("#(ly:make-moment 7/8)"), Some([7, 8]));
        assert_eq!(fraction_value("#(ly:make-moment 3 4)"), Some([3, 4]));
        assert_eq!(fraction_value("#(ly:make-moment x/8)"), None);
        assert_eq!(fraction_value("#t"), None);
    }
}
