//! The `%@instrument` annotation (`docs/notation.md`, "Instrument annotation"): a sound
//! id on the line above a part's `\new` in `\score` is the `<instrument-sound>` of that part's
//! starting `<score-instrument>`. The MIDI program, the names and the pitches stay as they are.
//!
//! The model keeps the line as a comment item beside the part's context, so both entry points
//! of the exporter read it. [`sounds`] counts the parts as `interp::Walker::context` creates
//! them for the contexts written in `\score`. Parts the interpreter makes on its own (music
//! outside a staff, a staff inside another staff's music) are not counted: such a score then
//! has another number of `<score-part>` elements than ids, and [`apply`] leaves it unchanged
//! rather than risk naming the wrong part.
//!
//! The model does not say whether a comment stood on a line of its own. An annotation after
//! code on its line is malformed, yet reads like one above the next part, so with the
//! source text at hand [`sounds`] reads no annotation of a source that holds one
//! ([`after_code`]). A model exported without its source text cannot be checked.

use std::collections::HashMap;

use ariolos_lex::Kind;
use ariolos_score::model::{
    Comment, Context, ContextKeyword, Item, Score, ScoreEntry, ScoreHead, ScoreItems, Top,
};

use crate::xml::El;

/// Deepest nesting of groups and variables followed; deeper contexts stay uncounted.
const MAX_DEPTH: usize = 64;

/// The contexts `interp::Walker::context` reads as a staff.
const STAVES: &[&str] = &[
    "Staff",
    "DrumStaff",
    "RhythmicStaff",
    "TabStaff",
    "VaticanaStaff",
    "MensuralStaff",
    "PetrucciStaff",
    "KievanStaff",
    "GregorianTranscriptionStaff",
];

/// Contexts whose music the interpreter does not read for further parts.
const CLOSED: &[&str] = &[
    "Voice",
    "CueVoice",
    "DrumVoice",
    "TabVoice",
    "NullVoice",
    "Dynamics",
    "ChordNames",
    "FiguredBass",
    "Devnull",
    "NoteNames",
    "FretBoards",
];

/// Tag functions can remove a context written in `\score`.
const TAG_FUNCTIONS: &[&str] = &[
    "tag",
    "keepWithTag",
    "removeWithTag",
    "pushToTag",
    "appendToTag",
];

/// The sound id of a `%@instrument <sound-id>` line comment: the kind, spaces or tabs, one id
/// of lowercase words joined by dots. Any other text is not an annotation here; the strict
/// gate reports malformed ones.
fn annotation(comment: &Comment) -> Option<&str> {
    if comment.block.is_some() {
        return None;
    }
    sound_id(&comment.text)
}

/// The sound id in the text of a line comment (without its `%`).
fn sound_id(text: &str) -> Option<&str> {
    let rest = text.strip_prefix("@instrument")?;
    if !rest.starts_with([' ', '\t']) {
        return None;
    }
    let id = rest.trim_matches([' ', '\t', '\r']);
    let word = |w: &str| {
        !w.is_empty()
            && !w.starts_with('-')
            && !w.ends_with('-')
            && w.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    id.split('.').all(word).then_some(id)
}

/// Whether an annotation of `source` stands after code on its line.
fn after_code(source: &str) -> bool {
    ariolos_lex::tokenize(source).iter().skip(1).any(|t| {
        t.kind == Kind::LineComment
            && !t.nl
            && t.text.strip_prefix('%').and_then(sound_id).is_some()
    })
}

/// How many music items after a context belong to it, as `interp`'s `context_args` counts
/// them: the model keeps the function of `\new PianoStaff \unfoldRepeats << .. >>` as the
/// context's music and the function's argument as the next item.
fn context_args(mut c: &Context) -> usize {
    for _ in 0..MAX_DEPTH {
        if matches!(c.context.as_str(), "ChordNames" | "FiguredBass" | "Lyrics") {
            return 0;
        }
        match &*c.music {
            Item::Context(inner) => c = inner,
            Item::Verbatim(v) if v.kind == "pitch_function" => return 1,
            Item::Verbatim(v) => {
                let tag = v.kind.strip_prefix("command:");
                return usize::from(tag.is_some_and(|name| TAG_FUNCTIONS.contains(&name)));
            }
            Item::Command(f) => {
                return match f.name.as_str() {
                    "unfoldRepeats" | "unfolded" | "void" => 1,
                    name if TAG_FUNCTIONS.contains(&name) => 2,
                    _ => 0,
                }
            }
            _ => return 0,
        }
    }
    0
}

/// Where the walk stands.
#[derive(Clone, Copy)]
struct At {
    /// Inside a PianoStaff or GrandStaff: its staves join that part.
    piano: bool,
    /// Still in the text of `\score` (not in a variable's value), where annotations count.
    written: bool,
    depth: usize,
}

struct Parts<'a> {
    vars: HashMap<&'a str, &'a Item>,
    /// Names of the staves created so far, which `\context Staff = "name"` continues.
    staves: Vec<&'a str>,
    /// One entry per part, in the interpreter's order.
    sounds: Vec<Option<String>>,
    /// The score holds something that may make a counted context no part of its own.
    doubt: bool,
}

impl<'a> Parts<'a> {
    /// One list of sibling items; `None` stands for an entry that is no music item. An
    /// annotation reaches the next sibling only across comments, and the first of several wins.
    /// A context takes the items after it that are arguments of its music ([`context_args`]).
    fn level(&mut self, mut items: impl Iterator<Item = Option<&'a Item>>, at: At) {
        let mut pending: Option<&'a str> = None;
        while let Some(item) = items.next() {
            match item {
                Some(Item::Comment(c)) => {
                    if at.written && pending.is_none() {
                        pending = annotation(c);
                    }
                }
                Some(Item::Context(c)) => {
                    let want = context_args(c);
                    let mut tail = Vec::with_capacity(want);
                    while tail.len() < want {
                        match items.next() {
                            Some(Some(Item::Comment(_)) | None) => {}
                            Some(Some(argument)) => tail.push(argument),
                            None => break,
                        }
                    }
                    self.context(c, pending.take(), &tail, at);
                }
                Some(other) => {
                    pending = None;
                    self.item(other, at);
                }
                None => pending = None,
            }
        }
    }

    fn item(&mut self, item: &'a Item, at: At) {
        if at.depth >= MAX_DEPTH {
            return;
        }
        let at = At {
            depth: at.depth + 1,
            ..at
        };
        match item {
            Item::Sim(g) | Item::Seq(g) => self.level(g.items.iter().map(Some), at),
            Item::Context(c) => self.context(c, None, &[], at),
            Item::Ref(r) => {
                if let Some(value) = self.vars.get(r.name.as_str()).copied() {
                    let at = At {
                        written: false,
                        ..at
                    };
                    self.item(value, at);
                }
            }
            Item::Command(c) if TAG_FUNCTIONS.contains(&c.name.as_str()) => self.doubt = true,
            _ => {}
        }
    }

    /// The music of a context and the items after the context that belong to it (`tail`), as
    /// `interp::Walker::context_music` reads them.
    fn music(&mut self, music: &'a Item, tail: &[&'a Item], at: At) {
        if let (Item::Context(c), false) = (music, tail.is_empty()) {
            if at.depth < MAX_DEPTH {
                let depth = at.depth + 1;
                self.context(c, None, tail, At { depth, ..at });
            }
            return;
        }
        self.item(music, at);
        for argument in tail {
            self.item(argument, at);
        }
    }

    /// `sound` is the annotation directly above this context, `tail` the items after it that
    /// are arguments of its music.
    fn context(&mut self, c: &'a Context, sound: Option<&'a str>, tail: &[&'a Item], at: At) {
        let new = c.keyword == ContextKeyword::New;
        let sound = sound.filter(|_| new).map(str::to_string);
        let kind = c.context.as_str();
        match kind {
            _ if STAVES.contains(&kind) => {
                if let (false, Some(name)) = (new, c.name.as_deref()) {
                    if self.staves.contains(&name) {
                        return;
                    }
                    // The name may belong to a staff made inside another staff's music; in a
                    // PianoStaff the staff joins that part either way.
                    if !at.piano {
                        self.doubt = true;
                    }
                }
                if let Some(name) = c.name.as_deref() {
                    self.staves.push(name);
                }
                if !at.piano {
                    self.sounds.push(sound.filter(|_| kind != "DrumStaff"));
                }
            }
            "PianoStaff" | "GrandStaff" => {
                self.sounds.push(sound);
                self.music(&c.music, tail, At { piano: true, ..at });
            }
            "StaffGroup" | "ChoirStaff" | "InnerStaffGroup" | "InnerChoirStaff" => {
                self.music(&c.music, tail, At { piano: false, ..at });
            }
            "Lyrics" => {
                // `\new Lyrics = "s" \new Staff ..`: the staff is made in the enclosing context.
                let mut music: &'a Item = &c.music;
                let mut hops = 0;
                while let Item::Context(inner) = music {
                    if inner.context != "Lyrics" || hops > MAX_DEPTH {
                        break;
                    }
                    music = &inner.music;
                    hops += 1;
                }
                if let Item::Context(inner) = music {
                    self.context(inner, None, &[], at);
                }
            }
            _ if CLOSED.contains(&kind) => {}
            _ => self.music(&c.music, tail, at),
        }
    }
}

/// The `\score` the exporter writes: the first one engraved (with `\layout`, or without
/// `\midi`), else the first, as `interp::Walker::run` picks it.
fn exported_score(score: &Score) -> Option<&ScoreItems> {
    let scores = || {
        score
            .head
            .iter()
            .chain(score.tail.iter())
            .filter_map(|t| match t {
                Top::Score(s) => Some(s),
                _ => None,
            })
    };
    let engraved = |s: &&ScoreItems| {
        let has = |head: ScoreHead| {
            s.items
                .iter()
                .any(|e| matches!(e, ScoreEntry::Block(b) if b.head == head))
        };
        has(ScoreHead::Layout) || !has(ScoreHead::Midi)
    };
    scores().find(engraved).or_else(|| scores().next())
}

/// The annotated sound id of every part of the exported `\score`, in MusicXML part order
/// (P1, P2, ..); `None` when no part has one or the parts cannot be told with certainty.
/// `source` is the text the model was parsed from, when the caller has it.
pub fn sounds(score: &Score, source: Option<&str>) -> Option<Vec<Option<String>>> {
    let block = exported_score(score)?;
    let mut vars = HashMap::new();
    for top in score.head.iter().chain(score.tail.iter()) {
        if let Top::Assign(a) = top {
            vars.insert(a.name.as_str(), &a.value);
        }
    }
    let mut parts = Parts {
        vars,
        staves: Vec::new(),
        sounds: Vec::new(),
        doubt: false,
    };
    let entries = block.items.iter().map(|e| match e {
        ScoreEntry::Item(item) => Some(item),
        ScoreEntry::Block(_) => None,
    });
    let at = At {
        piano: false,
        written: true,
        depth: 0,
    };
    parts.level(entries, at);
    if parts.doubt || parts.sounds.iter().all(Option::is_none) || source.is_some_and(after_code) {
        return None;
    }
    Some(parts.sounds)
}

fn attr<'e>(el: &'e El, name: &str) -> Option<&'e str> {
    el.attrs
        .iter()
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v.as_str())
}

/// Writes the ids from [`sounds`] into the part list of a built document. Nothing changes
/// unless the document has exactly one `<score-part>` per entry.
pub fn apply(root: &mut El, sounds: &[Option<String>]) {
    let Some(list) = root.children.iter_mut().find(|c| c.name == "part-list") else {
        return;
    };
    let parts = || list.children.iter().filter(|c| c.name == "score-part");
    if parts().count() != sounds.len() {
        return;
    }
    let parts = list.children.iter_mut().filter(|c| c.name == "score-part");
    for (part, sound) in parts.zip(sounds) {
        if let Some(sound) = sound {
            set_sound(part, sound);
        }
    }
}

/// Names the sound of the part's first instrument. A part of unpitched instruments keeps its
/// own: the exporter decides that by the notes, whatever staff they stand on.
fn set_sound(part: &mut El, sound: &str) {
    // A named part without a MIDI instrument states no instrument at all; it stays that way.
    let Some(at) = part
        .children
        .iter()
        .position(|c| c.name == "score-instrument")
    else {
        return;
    };
    let id = attr(&part.children[at], "id");
    let unpitched = part.children.iter().any(|c| {
        c.name == "midi-instrument"
            && attr(c, "id") == id
            && c.children.iter().any(|x| x.name == "midi-unpitched")
    });
    if unpitched {
        return;
    }
    let instrument = &mut part.children[at];
    match instrument
        .children
        .iter_mut()
        .find(|c| c.name == "instrument-sound")
    {
        Some(el) => el.text = Some(sound.to_string()),
        None => {
            // The DTD puts the sound directly after the instrument's name and abbreviation.
            let after = instrument
                .children
                .iter()
                .rposition(|c| matches!(c.name, "instrument-name" | "instrument-abbreviation"))
                .map_or(0, |i| i + 1);
            instrument
                .children
                .insert(after, El::text("instrument-sound", sound));
        }
    }
}
