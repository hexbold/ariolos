//! Walks the score model like LilyPond's iterators do: contexts, sequential and simultaneous
//! music, variables and bar variables, producing parts, staves and voices with timed events.

use std::collections::HashMap;

use ariolos_score::model::{
    AfterGrace, Bar, Base, BlockItem, Chord, Context, ContextKeyword, Dir, Duration, GraceKind,
    Item, LyricsKeyword, Note, Pitch, Post, Repeat, Rest, Score, ScoreEntry, Spacing, Step,
    Syllable, Top, TopHead, Tuplet,
};

use ariolos_score::voicing::Voicing;
use ariolos_score::{NoteNames, TextBarMusic};

use crate::error::{ExportError, R};
use crate::notation;
use crate::posts::{self, PostState};
use crate::q::Q;
use crate::text;
use crate::timeline::*;

mod symbols;

/// Upper bounds that keep a hostile model from exhausting time or memory.
const MAX_DEPTH: usize = 160;
const MAX_STEPS: usize = 4_000_000;
const MAX_EVENTS: usize = 1_000_000;
const MAX_INSTRUMENT_CHANGES: usize = 256;

#[derive(Clone)]
pub struct Ctx {
    pub part: Option<PartId>,
    pub staff: Option<StaffId>,
    pub voice: Option<VoiceId>,
    /// Inside a PianoStaff or GrandStaff: new staves join this part.
    pub multi: Option<PartId>,
    pub tuplets: Vec<TupletRef>,
    pub scale: Q,
    pub grace: Option<GraceInfo>,
    pub transpose: Option<Interval>,
    pub keep: Vec<Vec<String>>,
    pub remove: Vec<Vec<String>>,
    pub drum: bool,
    pub unfold: bool,
    /// The repeat whose body is being walked: where an `\alternative` nested in the body
    /// (e.g. inside a bar variable) gets its endings or its pass.
    pub repeat: Option<RepeatPass>,
    /// Group of the innermost StaffGroup-like context (for instrument names in \with).
    pub depth: usize,
    /// Inside a ChordNames or FiguredBass line (index into the walker's lines).
    pub symbols: Option<usize>,
    /// Chord-mode chords read as notes: no source token spells their pitches.
    pub mode_notes: bool,
    /// `\invertChords`, `\dropNote`, `\raiseNote` around the music, outermost first.
    pub voicing: Vec<Voicing>,
}

impl Ctx {
    fn root() -> Ctx {
        Ctx {
            part: None,
            staff: None,
            voice: None,
            multi: None,
            tuplets: Vec::new(),
            scale: Q::ONE,
            grace: None,
            transpose: None,
            keep: Vec::new(),
            remove: Vec::new(),
            drum: false,
            unfold: false,
            repeat: None,
            depth: 0,
            symbols: None,
            mode_notes: false,
            voicing: Vec::new(),
        }
    }
}

#[derive(Clone, Copy)]
pub enum RepeatPass {
    /// A printed repeat with this count; `segno`: a `\repeat segno` starting there.
    Volta { count: u32, segno: Option<Q> },
    /// Pass `pass` of `count` of an unfolded repeat.
    Unfold { pass: u32, count: u32 },
}

/// Per-voice state while walking.
#[derive(Default)]
pub struct VState {
    pub cur_staff: StaffId,
    pub stem: Option<Dir>,
    pub auto_beam: bool,
    pub posts: PostState,
    /// Acciaccatura/appoggiatura slur waiting for the next note after its group,
    /// which may itself be a grace note.
    pub grace_slur: Option<u32>,
    /// Name of the staff of the last `\change Staff`.
    pub change_to: Option<String>,
    /// Articulations and ornaments from `\after` (`\after 2. \turn c1`), with their moment:
    /// they go to the next note that sounds at that moment.
    pub delayed: Vec<(Q, Post)>,
    /// `\pitchedTrill`: the next note is the trilled note, the one after it its auxiliary.
    pub pitched_trill: PitchedTrill,
    /// Side of scripts without their own (`\voiceOne`: above, `\voiceTwo`: below).
    pub script_dir: Option<Dir>,
    /// Dynamics and hairpins from `\after`: they take effect after the post-events of the
    /// music they are attached to (`\after 2 \> e1\<` ends the crescendo at beat 3).
    pub delayed_dirs: Vec<(Q, StaffId, Post)>,
    /// A `\finger` written with no music before it in its sequence (`| \finger "3" g'1`):
    /// LilyPond engraves it on the next event, a grace note or rest included.
    pub standalone: Vec<Post>,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum PitchedTrill {
    #[default]
    None,
    Main,
    Aux,
}

/// The marks one staff writes for a `\repeat segno`, by the `seq` of their directions. A
/// `\segnoMark` or `\codaMark` may be walked later (a `\global` line), so the words and
/// sounds are settled at the end.
struct SegnoForm {
    start: Q,
    name: String,
    /// The segno at the start.
    segno: usize,
    /// The return instructions: (seq, end, times it returns, al Coda).
    returns: Vec<(usize, Q, usize, bool)>,
}

enum LyricTarget {
    Named(String),
    Voice(VoiceId),
    /// Lyrics without `\lyricsto`: aligned by their own durations from this moment.
    Timed {
        staff: Option<StaffId>,
        start: Q,
    },
}

struct LyricLine {
    target: LyricTarget,
    syllables: Vec<crate::lyrics::Syl>,
    /// The Lyrics context's own `associatedVoice`, which wins over `\lyricsto`.
    prefer: Option<String>,
    /// `\with { includeGraceNotes = ##t }`: grace notes take syllables from the start.
    graces: bool,
}

pub struct Walker<'a> {
    vars: HashMap<&'a str, &'a Item>,
    bars: HashMap<(&'a str, &'a str), &'a Bar>,
    /// Music of text-only bars read by the export parse, by (stream, label).
    text_music: HashMap<(&'a str, &'a str), &'a [Item]>,
    /// Note names of pitches the model keeps as text.
    names: NoteNames,
    anchors: &'a HashMap<usize, usize>,
    pub tl: Timeline,
    pub vstate: Vec<VState>,
    steps: usize,
    events: usize,
    seq: usize,
    /// `\alternative` blocks nested inside repeat bodies, read so far.
    nested_alternatives: usize,
    /// Moments of `\fine` (an instruction after one says "al Fine").
    fines: Vec<Q>,
    /// Start of each `\repeat segno` met (staves walk the same repeat): its marks' names.
    segnos: Vec<Q>,
    /// Marks of the segno repeats, settled once the whole score is walked (`finish_segnos`).
    segno_forms: Vec<SegnoForm>,
    /// `\segnoMark` and `\codaMark` by the `seq` of their directions: moment, sign and the
    /// number written (`None`: `\default`), counted once the score is walked (`finish_signs`).
    signs: Vec<(usize, Q, FormSign, Option<u32>)>,
    /// `vocalName` and `shortVocalName` of a part's staff at the start: its names where
    /// `instrumentName` / `shortInstrumentName` are unset (LilyPond prints the instrument
    /// name when both are set).
    vocal_names: HashMap<PartId, (Option<String>, Option<String>)>,
    /// Playback interpretation: `\unfolded` music in printed repeats is walked in place.
    playback: bool,
    /// The score the MIDI plays: the first with a `\midi` block.
    midi_score: bool,
    /// Directions as LilyPond engraves them (the MusicXML), not as the playback reads them
    /// (`PostState::engrave`).
    engrave: bool,
    /// Each voice's first-branch Voice context (`<< .. \\ .. >>`) when the branch ended, with
    /// its end: a branch starting there goes on in that context.
    branch_contexts: HashMap<VoiceId, (Q, posts::VoiceContext)>,
    /// LilyPond Voice contexts given out so far (`posts::VoiceContext::id`).
    contexts: usize,
    lyric_lines: Vec<LyricLine>,
    /// Indices into `lyric_lines` of lines printed above the staff (`alignAboveContext`).
    lyric_above: Vec<usize>,
    /// Named Lyrics contexts declared right before a staff (`\new Lyrics = "s" \new Staff`),
    /// with the names of the voices created in that staff.
    lyric_hosts: HashMap<String, Vec<String>>,
    created: Vec<VoiceId>,
    tuplet_ids: usize,
    last_staff: Option<StaffId>,
    numeric_time: bool,
    tempo_keys: Vec<(Q, String)>,
    /// Extra divisions needed by written notes that are not sounded as written (tremolos).
    pub extra_lengths: Vec<Q>,
    /// Source offset for the next note built from verbatim text.
    pending_src: Option<usize>,
    /// Directions met outside any staff.
    orphan_dirs: Vec<(Q, DirEv, usize)>,
    /// Clefs set after a `\change Staff` to a staff not created yet: (staff they would
    /// otherwise go to, the named staff, moment, seq, clef), placed once the score is walked.
    pending_clefs: Vec<(StaffId, String, Q, usize, Clef)>,
    /// Voice and end of the latest `<< .. \\ .. >>` branch k > 0 per (voice, k): a block
    /// that starts where it ended continues LilyPond's Voice context "k+1".
    branch_voices: HashMap<(VoiceId, usize), (VoiceId, Q)>,
    /// Chord and figure mode music the model keeps as text.
    modes: Option<&'a crate::chordmode::Modes>,
    /// ChordNames and FiguredBass lines.
    lines: Vec<symbols::Line>,
    /// Text span texts set on a staff before its voices exist, and `\once` ones.
    span_text: HashMap<StaffId, posts::SpanTexts>,
    span_once: HashMap<StaffId, posts::SpanTexts>,
    /// Mark settings made for a whole staff (pedal styles, `Staff.Hairpin.circled-tip`):
    /// voices created there later start with them.
    staff_marks: HashMap<StaffId, posts::MarkState>,
    /// `connectArpeggios` of a part's PianoStaff from a moment on (in walking order).
    connect_arpeggios: HashMap<PartId, Vec<(Q, bool)>>,
    /// The function arguments the next walked context takes (see `context_args`).
    context_tail: Vec<&'a Item>,
}

/// The text of `\override [Context.]TextSpanner.bound-details.left.text = "rit."` (or a
/// markup, or `.right.text`), whether it is the right one and whether it is `\once`; `None`
/// for any other override.
fn span_text(lily: &str) -> Option<(Vec<TextRun>, bool, bool)> {
    let rest = lily.trim();
    let once = rest.starts_with("\\once");
    let rest = rest.strip_prefix("\\once").map_or(rest, str::trim_start);
    let (path, value) = rest.strip_prefix("\\override")?.split_once('=')?;
    let path: String = path.chars().filter(|c| !c.is_whitespace()).collect();
    let is = |p: &str| path == p || path.ends_with(&format!(".{p}"));
    let right = if is("TextSpanner.bound-details.left.text") {
        false
    } else if is("TextSpanner.bound-details.right.text") {
        true
    } else {
        return None;
    };
    let value = value.trim();
    let value = value.strip_prefix('#').unwrap_or(value).trim_start();
    let runs = if value.starts_with('"') {
        vec![TextRun {
            text: text::unquote(value),
            italic: false,
            bold: false,
        }]
    } else if value.starts_with("\\markup") {
        text::markup_runs(value).0
    } else {
        return None;
    };
    let runs: Vec<TextRun> = runs
        .into_iter()
        .filter(|r| !r.text.trim().is_empty())
        .collect();
    (!runs.is_empty()).then_some((runs, right, once))
}

/// `[\once] \override [Context.]Hairpin.circled-tip = ##t` (or `\revert`): whether it is
/// `\once`, on, and set for a whole staff (a context other than Voice named).
fn circled_tip(lily: &str) -> Option<(bool, bool, bool)> {
    const PATH: &str = "Hairpin.circled-tip";
    let rest = lily.trim();
    let once = rest.starts_with("\\once");
    let rest = rest.strip_prefix("\\once").map_or(rest, str::trim_start);
    let (revert, rest) = match rest.strip_prefix("\\override") {
        Some(r) => (false, r),
        None => (true, rest.strip_prefix("\\revert")?),
    };
    let (path, value) = match rest.split_once('=') {
        Some((p, v)) => (p, Some(v.trim())),
        None => (rest, None),
    };
    let path: String = path.chars().filter(|c| !c.is_whitespace()).collect();
    let context = if path == PATH {
        None
    } else {
        Some(path.strip_suffix(&format!(".{PATH}"))?.to_string())
    };
    let staff = context.is_some_and(|c| c != "Voice");
    let on = !revert && value.is_some_and(|v| v == "##t");
    Some((once, on, staff))
}

/// `[\once] \override [Context.]NoteHead.style = #'style` (or `\revert`): whether it is
/// `\once`, the head (`None`: the normal one) and whether it is set for a whole staff.
fn notehead_style(lily: &str) -> Option<(bool, Option<Notehead>, bool)> {
    const PATH: &str = "NoteHead.style";
    let rest = lily.trim();
    let once = rest.starts_with("\\once");
    let rest = rest.strip_prefix("\\once").map_or(rest, str::trim_start);
    let (revert, rest) = match rest.strip_prefix("\\override") {
        Some(r) => (false, r),
        None => (true, rest.strip_prefix("\\revert")?),
    };
    let (path, value) = match rest.split_once('=') {
        Some((p, v)) => (p, Some(v.trim())),
        None => (rest, None),
    };
    let path: String = path.chars().filter(|c| !c.is_whitespace()).collect();
    let context = if path == PATH {
        None
    } else {
        Some(path.strip_suffix(&format!(".{PATH}"))?.to_string())
    };
    let staff = context.is_some_and(|c| c != "Voice");
    let head = match (revert, value) {
        (false, Some(v)) => Notehead::of_style(v.strip_prefix("#'")?.trim()),
        _ => None,
    };
    Some((once, head, staff))
}

/// Beam ends of `\beamExceptions` music: (closing note length, end position); a bar
/// check starts the position again. Other music is refused.
fn beam_ends_of(items: &[Item], scale: Q, pos: &mut Q, ends: &mut Vec<(Q, Q)>) -> R<()> {
    for it in items {
        let (dur, post) = match it {
            Item::Note(n) => (&n.dur, &n.post),
            Item::Chord(c) => (&c.dur, &c.post),
            Item::Rest(r) => (&r.dur, &r.post),
            Item::Skip(s) | Item::Mrest(s) => (&s.dur, &s.post),
            Item::Seq(g) => {
                beam_ends_of(&g.items, scale, pos, ends)?;
                continue;
            }
            Item::Tuplet(tu) => {
                let [n, d] = tu.ratio;
                let inner = scale.mul(Q::new(i128::from(d.get()), i128::from(n.get()))?)?;
                beam_ends_of(&tu.items, inner, pos, ends)?;
                continue;
            }
            Item::Barcheck(_) => {
                *pos = Q::ZERO;
                continue;
            }
            Item::Comment(_) => continue,
            _ => return Err(ExportError::unsupported("unreadable beamExceptions")),
        };
        let len = dur_len(dur)?.mul(scale)?;
        *pos = pos.add(len)?;
        let closes = post.iter().flatten().any(|p| {
            matches!(
                p,
                Post::Beam {
                    value: ariolos_score::model::BeamSide::Close
                }
            )
        });
        if closes {
            if ends.len() >= 256 {
                return Err(ExportError::unsupported("unreadable beamExceptions"));
            }
            ends.push((len, *pos));
        }
    }
    Ok(())
}

/// `\omit Accidental`, `\hide Accidental`, `\override Accidental.stencil = ##f` or
/// `.transparent = ##t` (with `\once`, a context, or undone by `\undo` / `\revert`):
/// (once, hidden, staff-wide).
fn accidental_hidden(lily: &str) -> Option<(bool, bool, bool)> {
    let mut words = lily.split_whitespace().peekable();
    let once = words
        .next_if(|w| *w == "\\once" || *w == "\\single")
        .is_some();
    let undo = words.next_if_eq(&"\\undo").is_some();
    let head = words.next()?;
    let rest: String = words.collect();
    let (path, hidden) = match head {
        "\\omit" | "\\hide" => (rest.as_str(), !undo),
        // On a chord member: `\tweak Accidental.stencil ##f`.
        "\\tweak" if !undo => {
            let (path, prop) = rest.split_once("##")?;
            let (path, name) = path.rsplit_once('.')?;
            let hidden = match (name, prop) {
                ("stencil", "f") | ("transparent", "t") => true,
                _ => return None,
            };
            (path, hidden)
        }
        "\\override" if !undo => {
            let (path, value) = rest.split_once('=')?;
            let hidden = match path.rsplit_once('.')?.1 {
                "stencil" => value == "##f",
                "transparent" => value == "##t",
                _ => return None,
            };
            (path.rsplit_once('.')?.0, hidden)
        }
        "\\revert" if !undo => {
            let (path, prop) = rest.rsplit_once('.')?;
            (
                matches!(prop, "stencil" | "transparent").then_some(path)?,
                false,
            )
        }
        _ => return None,
    };
    let staff = match path.split_once('.') {
        None if path == "Accidental" => false,
        Some((c, "Accidental")) => c != "Voice",
        _ => return None,
    };
    Some((once, hidden, staff))
}

fn base_len(base: Base) -> R<Q> {
    match base {
        Base::Fraction(n) => Q::new(1, i128::from(n)),
        Base::Breve => Ok(Q::int(2)),
        Base::Longa => Ok(Q::int(4)),
        Base::Maxima => Ok(Q::int(8)),
    }
}

/// Notated length of a duration (dots and `*n/m` included, tuplets not).
pub fn dur_len(d: &Duration) -> R<Q> {
    let base = base_len(d.base)?;
    let mut len = base;
    let mut add = base;
    for _ in 0..d.dots.map(|x| x.get()).unwrap_or(0) {
        add = add.mul(Q::new(1, 2)?)?;
        len = len.add(add)?;
    }
    if let Some([n, m]) = d.scale {
        len = len.mul(Q::new(i128::from(n.get()), i128::from(m.get()))?)?;
    }
    Ok(len)
}

pub fn written_of(d: &Duration) -> Written {
    let ty = match d.base {
        Base::Fraction(n) => NoteType::Frac(u32::from(n)),
        Base::Breve => NoteType::Breve,
        Base::Longa => NoteType::Long,
        Base::Maxima => NoteType::Maxima,
    };
    Written {
        ty,
        dots: d.dots.map(|x| x.get()).unwrap_or(0),
    }
}

pub fn step_index(step: Step) -> u8 {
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

/// The voicing function `name` with the number its text `\\name n` gives.
fn voicing_of(name: &str, lily: &str) -> Option<Voicing> {
    let arg = lily.trim_start().strip_prefix('\\')?.strip_prefix(name)?;
    let arg: String = arg
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '#')
        .collect();
    let n: i64 = arg.parse().ok()?;
    Voicing::from_command(name, n)
}

/// Moves chord notes by octaves as the voicing functions do (innermost first); a moved note
/// no longer has the octave its source token spells.
fn voice_heads(heads: &mut [Head], voicing: &[Voicing]) -> R<()> {
    if heads.iter().any(|h| h.drum.is_some()) {
        return Ok(());
    }
    let mut keys: Vec<(i64, i64)> = heads
        .iter()
        .map(|h| (i64::from(h.pitch.diatonic()), i64::from(h.pitch.alter)))
        .collect();
    let mut total = vec![0i64; heads.len()];
    for v in voicing.iter().rev() {
        let shifts = v.shifts(&keys);
        for ((k, t), s) in keys.iter_mut().zip(total.iter_mut()).zip(shifts) {
            k.0 += 7 * s;
            *t += s;
        }
    }
    for (h, s) in heads.iter_mut().zip(total) {
        if s == 0 {
            continue;
        }
        let octave = i64::from(h.pitch.octave) + s;
        h.pitch.octave = i8::try_from(octave)
            .ok()
            .filter(|o| (-20..=30).contains(o))
            .ok_or_else(|| ExportError::unsupported("voiced pitch out of range"))?;
        h.transposed = true;
    }
    Ok(())
}

pub fn spitch(p: &Pitch) -> SPitch {
    SPitch {
        step: step_index(p.step),
        alter: p.alter.halves(),
        octave: p.octave.unwrap_or(3),
    }
}

fn addr<T>(x: &T) -> usize {
    std::ptr::from_ref(x) as usize
}

fn mode_offset(mode: &str) -> Option<(i32, &'static str)> {
    Some(match mode {
        "major" => (0, "major"),
        "minor" => (-3, "minor"),
        "ionian" => (0, "ionian"),
        "dorian" => (-2, "dorian"),
        "phrygian" => (-4, "phrygian"),
        "lydian" => (1, "lydian"),
        "mixolydian" => (-1, "mixolydian"),
        "aeolian" => (-3, "aeolian"),
        "locrian" => (-5, "locrian"),
        _ => return None,
    })
}

pub fn key_of(tonic: SPitch, mode: &str) -> Option<Key> {
    if tonic.alter % 2 != 0 {
        return None;
    }
    let base = [0, 2, 4, -1, 1, 3, 5][usize::from(tonic.step)] + 7 * i32::from(tonic.alter / 2);
    let (off, name) = mode_offset(mode)?;
    let fifths = base + off;
    (-7..=7)
        .contains(&fifths)
        .then_some(Key { fifths, mode: name })
}

pub fn clef_of(name: &str) -> Option<Clef> {
    let (base, octave) = match name.find(['_', '^']) {
        Some(i) => {
            let digits: String = name[i + 1..]
                .chars()
                .filter(|c| c.is_ascii_digit())
                .collect();
            let shift = match digits.as_str() {
                "8" => 1,
                "15" => 2,
                _ => return None,
            };
            (
                &name[..i],
                if name.as_bytes()[i] == b'_' {
                    -shift
                } else {
                    shift
                },
            )
        }
        None => (name, 0),
    };
    let (sign, line) = match base {
        "treble" | "violin" | "G" | "G2" => ("G", 2),
        "french" | "G1" => ("G", 1),
        "GG" => ("G", 2),
        "tenorG" => ("G", 2),
        "soprano" | "C1" => ("C", 1),
        "mezzosoprano" | "C2" => ("C", 2),
        "alto" | "C" | "C3" => ("C", 3),
        "tenor" | "C4" => ("C", 4),
        "baritone" | "C5" => ("C", 5),
        "varbaritone" | "F3" => ("F", 3),
        "bass" | "F" | "F4" => ("F", 4),
        "subbass" | "F5" => ("F", 5),
        "percussion" => {
            return Some(Clef {
                sign: "percussion",
                line: None,
                octave: 0,
            })
        }
        "tab" | "moderntab" => ("TAB", 5),
        _ => return None,
    };
    let extra = match base {
        "GG" | "tenorG" => -1,
        _ => 0,
    };
    Some(Clef {
        sign,
        line: Some(line),
        octave: octave + extra,
    })
}

pub fn mark_letter(n: u32) -> String {
    // A..Z without I, then doubled letters, as LilyPond's default mark format.
    const LETTERS: &[u8] = b"ABCDEFGHJKLMNOPQRSTUVWXYZ";
    let n = n.max(1) as usize - 1;
    let c = LETTERS[n % LETTERS.len()] as char;
    c.to_string().repeat(n / LETTERS.len() + 1)
}

fn hint_of(item: &Item, depth: usize) -> Option<u32> {
    if depth > 8 {
        return None;
    }
    match item {
        Item::Command(c) => match c.name.as_str() {
            "voiceOne" => Some(0),
            "voiceTwo" => Some(1),
            "voiceThree" => Some(2),
            "voiceFour" => Some(3),
            _ => None,
        },
        Item::Seq(g) | Item::Sim(g) => {
            for it in g.items.iter().take(6) {
                if let Some(h) = hint_of(it, depth + 1) {
                    return Some(h);
                }
                if matches!(
                    it,
                    Item::Note(_) | Item::Chord(_) | Item::Rest(_) | Item::Mrest(_) | Item::Skip(_)
                ) {
                    return None;
                }
            }
            None
        }
        _ => None,
    }
}

impl<'a> Walker<'a> {
    pub fn new(
        score: &'a Score,
        anchors: &'a HashMap<usize, usize>,
        names: NoteNames,
        text_bars: &'a [TextBarMusic],
    ) -> R<Walker<'a>> {
        let mut vars = HashMap::new();
        for top in score.head.iter().chain(score.tail.iter()) {
            if let Top::Assign(a) = top {
                vars.insert(a.name.as_str(), &a.value);
            }
        }
        let mut bars = HashMap::new();
        for m in &score.measures {
            for (stream, bar) in &m.bars {
                bars.insert((stream.as_str(), m.label.as_str()), bar);
            }
        }
        let mut text_music = HashMap::new();
        for c in text_bars {
            let Some(m) = score.measures.get(c.measure) else {
                return Err(ExportError::model(
                    "text-only bar music outside the measures",
                ));
            };
            text_music.insert((c.stream.as_str(), m.label.as_str()), c.items.as_slice());
        }
        Ok(Walker {
            vars,
            bars,
            text_music,
            names,
            anchors,
            tl: Timeline::default(),
            vstate: Vec::new(),
            span_text: HashMap::new(),
            span_once: HashMap::new(),
            staff_marks: HashMap::new(),
            connect_arpeggios: HashMap::new(),
            steps: 0,
            events: 0,
            seq: 0,
            nested_alternatives: 0,
            fines: Vec::new(),
            segnos: Vec::new(),
            segno_forms: Vec::new(),
            signs: Vec::new(),
            vocal_names: HashMap::new(),
            playback: false,
            midi_score: false,
            engrave: true,
            branch_contexts: HashMap::new(),
            contexts: 0,
            lyric_lines: Vec::new(),
            lyric_above: Vec::new(),
            lyric_hosts: HashMap::new(),
            created: Vec::new(),
            tuplet_ids: 0,
            last_staff: None,
            numeric_time: false,
            tempo_keys: Vec::new(),
            extra_lengths: Vec::new(),
            pending_src: None,
            orphan_dirs: Vec::new(),
            pending_clefs: Vec::new(),
            branch_voices: HashMap::new(),
            modes: None,
            lines: Vec::new(),
            context_tail: Vec::new(),
        })
    }

    /// Chord and figure mode music read from the model's text (`chordmode::read`).
    pub fn with_modes(mut self, modes: &'a crate::chordmode::Modes) -> Walker<'a> {
        self.modes = Some(modes);
        self
    }

    /// The interpretation playback reads: `\unfolded` music inside printed repeats is walked
    /// where it stands and listed in `Timeline::unprinted`.
    pub fn for_playback(mut self) -> Walker<'a> {
        self.playback = true;
        self
    }

    /// The interpretation the MIDI reads: the first score with a `\midi` block, as LilyPond
    /// writes the MIDI of that score.
    pub fn for_midi(mut self) -> Walker<'a> {
        self.midi_score = true;
        self
    }

    /// Directions as the playback reads them rather than as LilyPond engraves them
    /// (`PostState::engrave`): every interpretation but the MusicXML's.
    pub fn for_interpretation(mut self) -> Walker<'a> {
        self.engrave = false;
        self
    }

    /// `\unfolded` music at `t`: printed inside an unfolded repeat, played in place in a
    /// playback interpretation, else left out.
    fn unfolded_music(&mut self, m: &'a Item, ctx: &mut Ctx, t: Q) -> R<Q> {
        if ctx.unfold || matches!(ctx.repeat, Some(RepeatPass::Unfold { .. })) {
            return self.walk(m, ctx, t);
        }
        if !self.playback {
            self.tl.unfolded = true;
            return Ok(t);
        }
        let end = self.walk(m, ctx, t)?;
        if end > t {
            self.tl.unprinted.push((t, end));
        }
        Ok(end)
    }

    fn step(&mut self) -> R<()> {
        self.steps += 1;
        if self.steps > MAX_STEPS {
            return Err(ExportError::limit("the score is too large to export"));
        }
        Ok(())
    }

    fn next_seq(&mut self) -> usize {
        self.seq += 1;
        self.seq
    }

    // ---- contexts --------------------------------------------------------------------------

    fn new_part(&mut self) -> PartId {
        self.tl.parts.push(Part {
            name: None,
            abbr: None,
            midi: None,
            staves: Vec::new(),
            dirs: Vec::new(),
            drum: false,
            changes: Vec::new(),
        });
        self.tl.parts.len() - 1
    }

    fn new_staff(&mut self, part: PartId, name: Option<String>, drum: bool) -> StaffId {
        let number = self.tl.parts[part].staves.len() as u32 + 1;
        self.tl.staves.push(Staff {
            part,
            number,
            name,
            clefs: Vec::new(),
            keys: Vec::new(),
            transpositions: Vec::new(),
            implicit_voice: None,
            drum,
            lines: None,
            clef_hidden: false,
        });
        let id = self.tl.staves.len() - 1;
        self.tl.parts[part].staves.push(id);
        if drum {
            self.tl.parts[part].drum = true;
        }
        self.last_staff = Some(id);
        id
    }

    fn new_voice(
        &mut self,
        staff: StaffId,
        name: Option<String>,
        hint: u32,
        merge_into: Option<VoiceId>,
    ) -> VoiceId {
        self.new_voice_p(staff, name, hint, merge_into, 0)
    }

    fn new_voice_p(
        &mut self,
        staff: StaffId,
        name: Option<String>,
        hint: u32,
        merge_into: Option<VoiceId>,
        priority: u8,
    ) -> VoiceId {
        let part = self.tl.staves[staff].part;
        self.tl.voices.push(Voice {
            part,
            home: staff,
            name,
            hint,
            priority,
            events: Vec::new(),
            merge_into,
            number: 0,
            branches: Vec::new(),
            null: false,
        });
        let mut vs = VState {
            cur_staff: staff,
            auto_beam: true,
            ..VState::default()
        };
        vs.posts.engrave = self.engrave;
        vs.posts.voice = self.tl.voices.len() - 1;
        vs.posts.engraved.id = self.new_context();
        vs.posts.span_text = self.span_text.get(&staff).cloned().unwrap_or_default();
        vs.posts.span_once = self.span_once.remove(&staff).unwrap_or_default();
        if let Some(m) = self.staff_marks.get(&staff) {
            vs.posts.marks = m.clone();
        }
        self.vstate.push(vs);
        self.tl.voices.len() - 1
    }

    /// A new LilyPond Voice context.
    fn new_context(&mut self) -> usize {
        self.contexts += 1;
        self.contexts
    }

    fn ensure_staff(&mut self, ctx: &mut Ctx) -> StaffId {
        if let Some(s) = ctx.staff {
            return s;
        }
        let part = match ctx.multi {
            Some(p) => p,
            None => self.new_part(),
        };
        let s = self.new_staff(part, None, ctx.drum);
        ctx.part = Some(part);
        ctx.staff = Some(s);
        s
    }

    fn ensure_voice(&mut self, ctx: &mut Ctx) -> VoiceId {
        if let Some(v) = ctx.voice {
            return v;
        }
        let s = self.ensure_staff(ctx);
        let v = match self.tl.staves[s].implicit_voice {
            Some(v) => v,
            None => {
                let v = self.new_voice(s, None, 0, None);
                self.tl.staves[s].implicit_voice = Some(v);
                v
            }
        };
        ctx.voice = Some(v);
        v
    }

    /// The staff that attributes such as `\clef` apply to right now.
    fn attr_staff(&mut self, ctx: &mut Ctx) -> StaffId {
        match ctx.voice {
            Some(v) => self.vstate[v].cur_staff,
            None => self.ensure_staff(ctx),
        }
    }

    fn apply_with(&mut self, part: PartId, items: &[BlockItem]) {
        for it in items {
            if let BlockItem::Assign(a) = it {
                self.set_property(part, &a.name, &a.value);
            }
        }
    }

    fn set_property(&mut self, part: PartId, name: &str, value: &str) {
        let runs = text::header_value(value);
        let joined = runs.map(|r| {
            r.iter()
                .map(|x| x.text.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        });
        if matches!(name, "vocalName" | "shortVocalName") {
            let names = self.vocal_names.entry(part).or_default();
            let slot = if name == "vocalName" {
                &mut names.0
            } else {
                &mut names.1
            };
            if slot.is_none() {
                *slot = joined;
            }
            return;
        }
        let p = &mut self.tl.parts[part];
        match name {
            "instrumentName" if p.name.is_none() => p.name = joined,
            "shortInstrumentName" if p.abbr.is_none() => p.abbr = joined,
            "midiInstrument" if p.midi.is_none() => p.midi = joined,
            _ => {}
        }
    }

    /// Parts without an instrument name take their vocal names, also in instrument changes.
    fn finish_vocal_names(&mut self) {
        for (part, (name, abbr)) in std::mem::take(&mut self.vocal_names) {
            let Some(p) = self.tl.parts.get_mut(part) else {
                continue;
            };
            if p.name.is_none() {
                p.name.clone_from(&name);
            }
            if p.abbr.is_none() {
                p.abbr.clone_from(&abbr);
            }
            for c in &mut p.changes {
                if c.name.is_none() {
                    c.name.clone_from(&name);
                }
                if c.abbr.is_none() {
                    c.abbr.clone_from(&abbr);
                }
            }
        }
    }

    /// `\set Staff.instrumentName`, `shortInstrumentName` or `midiInstrument` in the music.
    /// A value at the very start without one from the context names the part; any other is
    /// an instrument change from that moment (settings at one moment form one change).
    /// `layout::prepare` folds changes up to the part's first note into its start.
    fn set_property_at(&mut self, part: PartId, name: &str, value: &str, t: Q) {
        // Vocal names count at the start only (changes later are not read).
        if matches!(name, "vocalName" | "shortVocalName") {
            if t.is_zero() {
                self.set_property(part, name, value);
            }
            return;
        }
        if !matches!(
            name,
            "instrumentName" | "shortInstrumentName" | "midiInstrument"
        ) {
            return;
        }
        let p = &self.tl.parts[part];
        let unset = match name {
            "instrumentName" => p.name.is_none(),
            "shortInstrumentName" => p.abbr.is_none(),
            _ => p.midi.is_none(),
        };
        if unset && t.is_zero() && p.changes.is_empty() {
            self.set_property(part, name, value);
            return;
        }
        let Some(joined) = text::header_value(value).map(|r| {
            r.iter()
                .map(|x| x.text.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        }) else {
            return;
        };
        let p = &mut self.tl.parts[part];
        let pos = p.changes.partition_point(|c| c.at <= t);
        let same = pos > 0 && p.changes[pos - 1].at == t;
        let i = if same {
            pos - 1
        } else {
            if p.changes.len() >= MAX_INSTRUMENT_CHANGES {
                return;
            }
            let base = match pos.checked_sub(1) {
                Some(k) => p.changes[k].clone(),
                None => InstrumentChange {
                    at: t,
                    name: p.name.clone(),
                    abbr: p.abbr.clone(),
                    midi: p.midi.clone(),
                },
            };
            p.changes.insert(pos, InstrumentChange { at: t, ..base });
            pos
        };
        let change = &mut p.changes[i];
        match name {
            "instrumentName" => change.name = Some(joined),
            "shortInstrumentName" => change.abbr = Some(joined),
            _ => change.midi = Some(joined),
        }
    }

    // ---- entry -----------------------------------------------------------------------------

    pub fn run(mut self, score: &'a Score) -> R<(Timeline, Vec<VState>, Vec<Q>)> {
        for top in score.head.iter().chain(score.tail.iter()) {
            if let Top::Block(b) = top {
                if b.head == TopHead::Header {
                    self.read_header(&b.items);
                }
            }
        }
        let mut music: Vec<&'a Item> = Vec::new();
        let mut score_header: Vec<&'a [BlockItem]> = Vec::new();
        // LilyPond engraves every \score with a \layout block (or with neither \layout nor
        // \midi); a \midi-only score is for playback. The first engraved one is exported.
        let scores: Vec<&'a ariolos_score::model::ScoreItems> = score
            .head
            .iter()
            .chain(score.tail.iter())
            .filter_map(|t| match t {
                Top::Score(s) => Some(s),
                _ => None,
            })
            .collect();
        let engraved = |s: &ariolos_score::model::ScoreItems| {
            let heads: Vec<ariolos_score::model::ScoreHead> = s
                .items
                .iter()
                .filter_map(|e| match e {
                    ScoreEntry::Block(b) => Some(b.head),
                    ScoreEntry::Item(_) => None,
                })
                .collect();
            heads.contains(&ariolos_score::model::ScoreHead::Layout)
                || !heads.contains(&ariolos_score::model::ScoreHead::Midi)
        };
        let has_midi = |s: &ariolos_score::model::ScoreItems| {
            s.items.iter().any(|e| {
                matches!(e, ScoreEntry::Block(b) if b.head == ariolos_score::model::ScoreHead::Midi)
            })
        };
        let printed = scores
            .iter()
            .copied()
            .find(|s| engraved(s))
            .or_else(|| scores.first().copied());
        let chosen = scores
            .iter()
            .copied()
            .find(|s| self.midi_score && has_midi(s))
            .or(printed);
        self.tl.other_score = match (chosen, printed) {
            (Some(a), Some(b)) => !std::ptr::eq(a, b),
            _ => false,
        };
        let found = chosen.is_some();
        if let Some(s) = chosen {
            for e in &s.items {
                match e {
                    ScoreEntry::Item(it) => music.push(it),
                    ScoreEntry::Block(b) => {
                        if b.head == ariolos_score::model::ScoreHead::Header {
                            score_header.push(&b.items);
                        }
                    }
                }
            }
        }
        if !found {
            for top in score.head.iter().chain(score.tail.iter()) {
                if let Top::Expr(e) = top {
                    music.push(&e.value);
                }
            }
        }
        for items in score_header {
            self.read_header(items);
        }
        if music.is_empty() {
            return Err(ExportError::unsupported("the score has no music"));
        }
        let mut ctx = Ctx::root();
        let items: Vec<&'a Item> = music;
        self.walk_list(&items, &mut ctx, Q::ZERO)?;
        self.close_open_hairpins();
        self.resolve_staff_changes();
        if let Some(&staff) = self.tl.parts.first().and_then(|p| p.staves.first()) {
            for (at, dir, seq) in std::mem::take(&mut self.orphan_dirs) {
                self.tl.parts[0].dirs.push(TimedDir {
                    dir,
                    anchor: Anchor::Time {
                        staff,
                        voice: None,
                        at,
                    },
                    seq,
                });
            }
        }
        self.finish_lyrics()?;
        self.finish_symbols();
        self.finish_vocal_names();
        let end = self
            .tl
            .voices
            .iter()
            .flat_map(|v| v.events.iter())
            .map(|e| e.onset.add(e.dur))
            .collect::<R<Vec<Q>>>()?
            .into_iter()
            .fold(Q::ZERO, Q::max);
        self.tl.end = end;
        self.finish_signs();
        self.finish_segnos();
        self.finish_form();
        // Staves walk the same `\unfolded` music: one list of disjoint stretches.
        self.tl.unprinted.sort();
        let mut merged: Vec<(Q, Q)> = Vec::new();
        for (a, b) in std::mem::take(&mut self.tl.unprinted) {
            match merged.last_mut() {
                Some(last) if a <= last.1 => last.1 = last.1.max(b),
                _ => merged.push((a, b)),
            }
        }
        self.tl.unprinted = merged;
        Ok((self.tl, self.vstate, self.extra_lengths))
    }

    /// `\fine` at the written end prints only its bar line (LilyPond); elsewhere "Fine",
    /// played as the end only in a part that has a D.C. or D.S.
    fn finish_form(&mut self) {
        let end = self.tl.end;
        for part in &mut self.tl.parts {
            let is_fine = |k: &DirKind| matches!(k, DirKind::Form { sound, .. } if sound.iter().any(|(a, _)| *a == "fine"));
            part.dirs.retain(|d| {
                let Anchor::Time { at, .. } = d.anchor;
                !(is_fine(&d.dir.kind) && at >= end)
            });
            let jumps = part.dirs.iter().any(|d| {
                matches!(&d.dir.kind, DirKind::Form { sound, .. }
                    if sound.iter().any(|(a, _)| *a == "dacapo" || *a == "dalsegno"))
            });
            if !jumps {
                for d in &mut part.dirs {
                    if let DirKind::Form { sound, .. } = &mut d.dir.kind {
                        sound.retain(|(a, _)| *a != "fine");
                    }
                }
            }
        }
    }

    fn read_header(&mut self, items: &[BlockItem]) {
        for it in items {
            if let BlockItem::Assign(a) = it {
                if let Some(runs) = text::header_value(&a.value) {
                    self.tl.header.fields.push((a.name.clone(), runs));
                } else {
                    // An explicit ##f removes an earlier value.
                    self.tl.header.fields.retain(|(k, _)| k != &a.name);
                }
            }
        }
    }

    // ---- music -------------------------------------------------------------------------------

    /// Walks a sequence of items (sequential music), handling functions whose arguments are
    /// the following items.
    fn walk_list(&mut self, items: &[&'a Item], ctx: &mut Ctx, mut t: Q) -> R<Q> {
        let mut i = 0;
        let mut last_created = self.created.len();
        // Whether the item before this one (comments aside) created an event.
        let mut after_event = false;
        let mut events_before = self.created.len();
        while i < items.len() {
            self.step()?;
            let it = items[i];
            if !matches!(it, Item::Comment(_)) {
                after_event = self.created.len() > events_before;
                events_before = self.created.len();
            }
            match it {
                Item::Command(c)
                    if matches!(
                        c.name.as_str(),
                        "tag" | "keepWithTag" | "removeWithTag" | "pushToTag" | "appendToTag"
                    ) =>
                {
                    let syms = items.get(i + 1).map(|s| symbols_of(s)).unwrap_or_default();
                    let music = items.get(i + 2).copied();
                    i += 3;
                    if let Some(m) = music {
                        last_created = self.created.len();
                        t = self.apply_tag_function(&c.name, syms, m, ctx, t)?;
                    }
                    continue;
                }
                // `\alternative` inside a repeat's body (LilyPond 2.24), e.g. in a bar variable.
                Item::Command(c) if c.name == "alternative" && ctx.repeat.is_some() => {
                    let mut alts: Alternatives<'a> = Vec::new();
                    match items.get(i + 1).copied() {
                        Some(Item::Seq(g)) => collect_alternatives(&g.items, &mut alts),
                        Some(other) => alts.push(Alt {
                            numbers: None,
                            music: other,
                            plays: None,
                        }),
                        None => {}
                    }
                    i += 2;
                    if alts.is_empty() {
                        continue;
                    }
                    self.nested_alternatives += 1;
                    last_created = self.created.len();
                    let outer = ctx.repeat.take();
                    let walked = match outer {
                        Some(RepeatPass::Volta { count, segno }) => {
                            self.endings(alts, count, segno, ctx, t)
                        }
                        Some(RepeatPass::Unfold { pass, count }) => {
                            let idx = pass_alternative(&alts, pass, count);
                            self.unfolded_alt(&alts[idx], pass, ctx, t)
                        }
                        None => Ok(t),
                    };
                    ctx.repeat = outer;
                    t = walked?;
                    continue;
                }
                Item::Verbatim(v) if v.kind.starts_with("command:") => {
                    let name = &v.kind["command:".len()..];
                    match name {
                        "tag" | "keepWithTag" | "removeWithTag" | "pushToTag" | "appendToTag" => {
                            let syms = text::tag_symbols(&v.lily);
                            if let Some(m) = items.get(i + 1).copied() {
                                last_created = self.created.len();
                                t = self.apply_tag_function(name, syms, m, ctx, t)?;
                            }
                            i += 2;
                            continue;
                        }
                        "volta" => {
                            // `\volta n music` outside \alternative: printed with the body,
                            // played only on the listed passes.
                            let (nums, used) =
                                volta_numbers(&v.lily, items[i + 1..].iter().copied());
                            let Some(m) = items.get(i + 1 + used).copied() else {
                                i += 1 + used;
                                continue;
                            };
                            i += 2 + used;
                            last_created = self.created.len();
                            match ctx.repeat {
                                Some(RepeatPass::Unfold { pass, .. }) => {
                                    if nums.contains(&pass) {
                                        t = self.walk(m, ctx, t)?;
                                    }
                                }
                                Some(RepeatPass::Volta { .. }) => {
                                    let from = t;
                                    t = self.walk(m, ctx, t)?;
                                    self.tl.volta_music.push((from, t, nums));
                                }
                                None => t = self.walk(m, ctx, t)?,
                            }
                            continue;
                        }
                        "invertChords" | "dropNote" | "raiseNote" => {
                            let Some(v) = voicing_of(name, &v.lily) else {
                                return Err(ExportError::unsupported(
                                    "unreadable chord voicing function",
                                ));
                            };
                            if let Some(m) = items.get(i + 1).copied() {
                                let mut c2 = ctx.clone();
                                c2.voicing.push(v);
                                last_created = self.created.len();
                                t = self.walk(m, &mut c2, t)?;
                                self.adopt(ctx, &c2);
                            }
                            i += 2;
                            continue;
                        }
                        // `\finger "3"` as its own item: after music it is a post-event of the
                        // event before it (also after a `{ }` group); at the start of a
                        // sequence, after a bar check or a command, of the next event.
                        "finger" => {
                            if let Some(p) = self.verbatim_post(&v.lily, 0) {
                                let voice = self.ensure_voice(ctx);
                                if after_event {
                                    let st = &mut self.vstate[voice].posts;
                                    if let Some(prev) = self.tl.voices[voice].events.last_mut() {
                                        posts::apply(prev, &[p], st);
                                    }
                                } else if self.vstate[voice].standalone.len() < 64 {
                                    self.vstate[voice].standalone.push(p);
                                }
                            }
                            i += 1;
                            continue;
                        }
                        _ => {}
                    }
                }
                // A `q` inside a voicing function repeats the chord as already voiced.
                Item::Verbatim(v) if v.kind == "voicing_reset" => {
                    if let Some(m) = items.get(i + 1).copied() {
                        let mut c2 = ctx.clone();
                        c2.voicing.clear();
                        last_created = self.created.len();
                        t = self.walk(m, &mut c2, t)?;
                        self.adopt(ctx, &c2);
                    }
                    i += 2;
                    continue;
                }
                Item::Verbatim(v) if v.kind == "pitch_function" => {
                    let words = text::command_args(&v.lily);
                    let name = v.lily.trim_start_matches('\\');
                    if name.starts_with("transpose") && words.len() == 2 {
                        let (Some(from), Some(to)) = (
                            text::pitch_token(&words[0], self.names),
                            text::pitch_token(&words[1], self.names),
                        ) else {
                            return Err(ExportError::unsupported("unreadable \\transpose pitches"));
                        };
                        let iv = Interval::between(from, to);
                        if let Some(m) = items.get(i + 1).copied() {
                            let mut c2 = ctx.clone();
                            c2.transpose = Some(match ctx.transpose {
                                Some(o) => o.then(iv),
                                None => iv,
                            });
                            last_created = self.created.len();
                            t = self.walk(m, &mut c2, t)?;
                            self.adopt(ctx, &c2);
                        }
                        i += 2;
                        continue;
                    }
                    if name.starts_with("absolute") {
                        i += 1;
                        continue;
                    }
                    return Err(ExportError::unsupported(
                        "\\relative and \\fixed music is not supported",
                    ));
                }
                Item::Command(c) if c.name == "unfolded" => {
                    if let Some(m) = items.get(i + 1).copied() {
                        last_created = self.created.len();
                        t = self.unfolded_music(m, ctx, t)?;
                    }
                    i += 2;
                    continue;
                }
                Item::Command(c) if c.name == "unfoldRepeats" => {
                    if let Some(m) = items.get(i + 1).copied() {
                        let mut c2 = ctx.clone();
                        c2.unfold = true;
                        last_created = self.created.len();
                        t = self.walk(m, &mut c2, t)?;
                        self.adopt(ctx, &c2);
                    }
                    i += 2;
                    continue;
                }
                Item::Command(c) if c.name == "void" => {
                    i += 2;
                    continue;
                }
                Item::Lyrics(l) if l.keyword == Some(LyricsKeyword::Addlyrics) => {
                    let target = self.created.get(last_created).copied();
                    if let Some(v) = target {
                        let mut syl = Vec::new();
                        collect_syllables_items(&l.items, &mut syl)?;
                        self.lyric_lines.push(LyricLine {
                            target: LyricTarget::Voice(v),
                            syllables: syl,
                            prefer: None,
                            graces: false,
                        });
                    }
                    i += 1;
                    continue;
                }
                Item::Addlyrics(a) => {
                    let target = self.created.get(last_created).copied();
                    if let Some(v) = target {
                        let mut syl = Vec::new();
                        self.collect_syllables(&a.music, &mut syl, 0)?;
                        self.lyric_lines.push(LyricLine {
                            target: LyricTarget::Voice(v),
                            syllables: syl,
                            prefer: None,
                            graces: false,
                        });
                    }
                    i += 1;
                    continue;
                }
                // `\set Timing.beatStructure = 2,2,3`: the parser ends the value at the first
                // comma and keeps `,2,3` as the next verbatim piece.
                Item::Verbatim(v) if v.kind == "set:beatStructure" => {
                    let rest = match items.get(i + 1).copied() {
                        Some(Item::Verbatim(r)) if r.kind == "other" => Some(r.lily.trim()),
                        _ => None,
                    };
                    let list = rest.filter(|r| {
                        r.starts_with(',')
                            && r.len() <= 256
                            && r.split(',')
                                .skip(1)
                                .all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
                    });
                    if let (Some(list), Some((_, value))) = (list, v.lily.split_once('=')) {
                        self.set_beat_property(
                            "beatStructure",
                            &format!("{}{list}", value.trim()),
                            t,
                        );
                        i += 2;
                        continue;
                    }
                }
                // `\set Timing.beamExceptions = \beamExceptions { 8[ 8 8] 8[ 8] }`: the
                // music is the function's argument, not notes to play.
                Item::Verbatim(v)
                    if v.kind == "set:beamExceptions"
                        && v.lily.trim_end().ends_with("\\beamExceptions") =>
                {
                    let Some(Item::Seq(g)) = items.get(i + 1).copied() else {
                        return Err(ExportError::unsupported("unreadable beamExceptions"));
                    };
                    let mut ends = Vec::new();
                    let mut pos = Q::ZERO;
                    beam_ends_of(&g.items, Q::ONE, &mut pos, &mut ends)?;
                    let mut rule = self.tl.beat_rule_at(t).cloned().unwrap_or_default();
                    rule.exceptions = Some(notation::exceptions_from_ends(&ends)?);
                    let seq = self.next_seq();
                    self.tl.beat_rules.push((t, seq, rule));
                    i += 2;
                    continue;
                }
                Item::Verbatim(v) if v.kind == "other" => {
                    // A note the parser kept verbatim (it carries a tagged post-event).
                    if let Some(consumed) = self.verbatim_note(items, i, ctx, &mut t)? {
                        i += consumed;
                        continue;
                    }
                }
                _ => {}
            }
            last_created = self.created.len();
            let (tail, used) = context_tail(it, items[i + 1..].iter().copied());
            self.context_tail = tail;
            let walked = self.walk(it, ctx, t);
            self.context_tail.clear();
            t = walked?;
            i += 1 + used;
        }
        Ok(t)
    }

    /// Takes over the voice/staff a nested walk created, as music continues in it.
    fn adopt(&self, ctx: &mut Ctx, inner: &Ctx) {
        if ctx.voice.is_none() && inner.staff == ctx.staff {
            ctx.voice = inner.voice;
        }
        if ctx.staff.is_none() {
            ctx.staff = inner.staff;
            ctx.part = inner.part;
            if ctx.voice.is_none() {
                ctx.voice = inner.voice;
            }
        }
    }

    fn apply_tag_function(
        &mut self,
        name: &str,
        syms: Vec<String>,
        music: &'a Item,
        ctx: &mut Ctx,
        t: Q,
    ) -> R<Q> {
        let mut c2 = ctx.clone();
        match name {
            "tag" => {
                let keep_ok = c2.keep.iter().all(|k| k.iter().any(|s| syms.contains(s)));
                let remove_hit = c2.remove.iter().any(|r| r.iter().any(|s| syms.contains(s)));
                if !keep_ok || remove_hit {
                    return Ok(t);
                }
            }
            "keepWithTag" => c2.keep.push(syms),
            "removeWithTag" => c2.remove.push(syms),
            _ => {}
        }
        let end = self.walk(music, &mut c2, t)?;
        self.adopt(ctx, &c2);
        Ok(end)
    }

    /// `f'4 -\tag #'x \p`: a note and tagged post-events the parser kept as verbatim pieces.
    fn verbatim_note(
        &mut self,
        items: &[&'a Item],
        i: usize,
        ctx: &mut Ctx,
        t: &mut Q,
    ) -> R<Option<usize>> {
        let Item::Verbatim(v) = items[i] else {
            return Ok(None);
        };
        // Post-events written before the note after a group (`{ a'2( } )a'2`) or a grace note
        // belong to the event before them.
        let body = v.lily.trim_start_matches([')', '(', '~', '[', ']']);
        let Some((pitch, dur)) = parse_note_text(body, self.names) else {
            return Ok(None);
        };
        let leading = &v.lily[..v.lily.len() - body.len()];
        if !leading.is_empty() {
            let voice = self.ensure_voice(ctx);
            let posts: Vec<Post> = leading
                .chars()
                .map(|c| match c {
                    ')' => Post::Slur {
                        value: ariolos_score::model::SlurSide::Close,
                        dir: None,
                    },
                    '(' => Post::Slur {
                        value: ariolos_score::model::SlurSide::Open,
                        dir: None,
                    },
                    '[' => Post::Beam {
                        value: ariolos_score::model::BeamSide::Open,
                    },
                    ']' => Post::Beam {
                        value: ariolos_score::model::BeamSide::Close,
                    },
                    _ => Post::Tie { dir: None },
                })
                .collect();
            let st = &mut self.vstate[voice].posts;
            if let Some(prev) = self.tl.voices[voice].events.last_mut() {
                posts::apply(prev, &posts, st);
            }
        }
        let mut consumed = 1;
        let mut post = Vec::new();
        loop {
            match items.get(i + consumed) {
                Some(Item::Verbatim(x))
                    if x.lily == "-\\tag" || x.lily == "^\\tag" || x.lily == "_\\tag" =>
                {
                    let syms = items
                        .get(i + consumed + 1)
                        .map(|s| symbols_of(s))
                        .unwrap_or_default();
                    let p = items.get(i + consumed + 2).and_then(|s| match s {
                        Item::Verbatim(y) => parse_post_text(&y.lily),
                        _ => None,
                    });
                    consumed += 3;
                    let keep_ok = ctx.keep.iter().all(|k| k.iter().any(|s| syms.contains(s)));
                    let remove_hit = ctx
                        .remove
                        .iter()
                        .any(|r| r.iter().any(|s| syms.contains(s)));
                    if let (Some(p), true, false) = (p, keep_ok, remove_hit) {
                        post.push(p);
                    }
                }
                Some(Item::Verbatim(x)) => match parse_post_text(&x.lily) {
                    Some(p) => {
                        post.push(p);
                        consumed += 1;
                    }
                    None => break,
                },
                _ => break,
            }
        }
        let note = Note {
            pitch: Some(pitch),
            drum: None,
            accidental: None,
            dur,
            tremolo: None,
            post: (!post.is_empty()).then_some(post),
        };
        self.pending_src = self.anchors.get(&addr(v)).copied();
        *t = self.note(&note, ctx, *t)?;
        Ok(Some(consumed))
    }

    pub fn walk(&mut self, item: &'a Item, ctx: &mut Ctx, t: Q) -> R<Q> {
        self.step()?;
        if ctx.depth > MAX_DEPTH {
            return Err(ExportError::limit("music is nested too deeply"));
        }
        ctx.depth += 1;
        let r = self.walk_inner(item, ctx, t);
        ctx.depth -= 1;
        r
    }

    fn walk_inner(&mut self, item: &'a Item, ctx: &mut Ctx, t: Q) -> R<Q> {
        if let Some(end) = self.symbol_item(item, ctx, t)? {
            return Ok(end);
        }
        match item {
            Item::Note(n) => self.note(n, ctx, t),
            Item::Chord(c) => self.chord(c, ctx, t),
            Item::Rest(r) => self.rest(r, ctx, t),
            Item::Mrest(s) => self.spacing(s, true, ctx, t),
            Item::Skip(s) => self.spacing(s, false, ctx, t),
            Item::Tuplet(tp) => self.tuplet(tp, ctx, t),
            Item::Grace(g) => {
                let mut c2 = ctx.clone();
                let slash = matches!(g.kind, GraceKind::Acciaccatura | GraceKind::SlashedGrace);
                // Inside after-grace music the notes stay after-graces with its share.
                let outer = ctx.grace.filter(|o| o.after);
                c2.grace = Some(GraceInfo {
                    slash,
                    length: Q::ZERO,
                    steal_previous: outer.and_then(|o| o.steal_previous),
                    after: outer.is_some(),
                });
                let v = self.ensure_voice(ctx);
                c2.voice = Some(v);
                let first_event = self.tl.voices[v].events.len();
                let items: Vec<&'a Item> = g.items.iter().collect();
                self.walk_list(&items, &mut c2, t)?;
                if matches!(g.kind, GraceKind::Acciaccatura | GraceKind::Appoggiatura)
                    && self.tl.voices[v].events.len() > first_event
                {
                    let n = self.vstate[v].posts.alloc_slur();
                    let first = &mut self.tl.voices[v].events[first_event];
                    first.marks.push(Mark::Slur(Side::Start, n));
                    // A preceding group's stop and this start cancel for the lyric
                    // melisma balance; the two actual slur marks remain on the note.
                    first.grace_slur = match first.grace_slur {
                        Some(Side::Stop) => None,
                        _ => Some(Side::Start),
                    };
                    self.vstate[v].grace_slur = Some(n);
                }
                Ok(t)
            }
            Item::AfterGrace(a) => self.after_grace(a, ctx, t),
            Item::Seq(g) => {
                let items: Vec<&'a Item> = g.items.iter().collect();
                self.walk_list(&items, ctx, t)
            }
            Item::Sim(g) => self.sim(&g.items, ctx, t),
            Item::VoiceSep(_) | Item::Barcheck(_) | Item::Comment(_) => Ok(t),
            Item::Clef(c) => {
                let Some(clef) = clef_of(&c.value) else {
                    return Err(ExportError::unsupported("unknown clef"));
                };
                let s = self.attr_staff(ctx);
                let seq = self.next_seq();
                // A voice moved to a staff that does not exist yet sets that staff's clef.
                self.record_staff_command(seq, ctx.voice);
                let pending = ctx
                    .voice
                    .and_then(|v| self.vstate[v].change_to.clone())
                    .filter(|name| self.tl.staves[s].name.as_ref() != Some(name));
                match pending {
                    Some(name) => self.pending_clefs.push((s, name, t, seq, clef)),
                    None => self.tl.staves[s].clefs.push((t, seq, clef)),
                }
                self.note_src(seq, addr(c));
                Ok(t)
            }
            Item::Key(k) => {
                let mut tonic = spitch(&k.tonic);
                if let Some(iv) = ctx.transpose {
                    tonic = tonic
                        .transposed(iv)
                        .ok_or_else(|| ExportError::unsupported("transposed key out of range"))?;
                }
                let Some(key) = key_of(tonic, &k.mode) else {
                    return Err(ExportError::unsupported("unsupported key signature"));
                };
                let s = self.attr_staff(ctx);
                let seq = self.next_seq();
                self.tl.staves[s].keys.push((t, seq, key));
                self.note_src(seq, addr(k));
                Ok(t)
            }
            Item::Time(tm) => {
                self.beat_rule(t, BeatRule::default());
                if let Some(seq) = self.time(&tm.value, ctx, t)? {
                    self.note_src(seq, addr(tm));
                }
                if let Some(o) = self.anchors.get(&addr(tm)).copied() {
                    let part = self.attr_part(ctx);
                    self.tl.time_srcs.entry((part, t)).or_insert(o);
                }
                Ok(t)
            }
            Item::Partial(p) => {
                let len = dur_len(&p.dur)?;
                if !self.tl.partials.iter().any(|(m, _)| *m == t) {
                    self.tl.partials.push((t, len));
                }
                Ok(t)
            }
            Item::Tempo(tp) => {
                let mut words = Vec::new();
                if let Some(text) = &tp.text {
                    words.push(TextRun {
                        text: text.clone(),
                        italic: false,
                        bold: false,
                    });
                }
                let mut relation = None;
                if let Some(lily) = &tp.text_lily {
                    match text::markup_rhythm_relation(lily) {
                        Some((left, right, rest)) => {
                            words.extend(text::markup_runs(&rest).0);
                            relation = Some(DirKind::MetricRelation(left, right));
                        }
                        None => words.extend(text::markup_runs(lily).0),
                    }
                }
                if let Some(kind) = relation {
                    let key = format!("{kind:?}");
                    if !self.tempo_keys.iter().any(|(m, k)| *m == t && *k == key) {
                        self.tempo_keys.push((t, key));
                        self.timed_dir(
                            ctx,
                            t,
                            DirEv {
                                kind,
                                placement: Some("above"),
                                src: self.anchors.get(&addr(tp)).copied(),
                                tag: None,
                            },
                        );
                    }
                    if words.is_empty() && tp.unit.is_none() {
                        return Ok(t);
                    }
                }
                let unit = tp.unit.as_ref().map(written_of);
                let bpm = tp.bpm.as_ref().map(|b| {
                    let v = b.values();
                    (v[0], v.get(1).copied())
                });
                let key = format!("{words:?}{unit:?}{bpm:?}");
                if self.tempo_keys.iter().any(|(m, k)| *m == t && *k == key) {
                    return Ok(t);
                }
                self.tempo_keys.push((t, key));
                self.timed_dir(
                    ctx,
                    t,
                    DirEv {
                        kind: DirKind::Tempo { words, unit, bpm },
                        placement: Some("above"),
                        src: self.anchors.get(&addr(tp)).copied(),
                        tag: None,
                    },
                );
                Ok(t)
            }
            Item::Barline(b) => {
                self.barline(&b.value, t);
                Ok(t)
            }
            Item::Ottava(o) => {
                let v = self.ensure_voice(ctx);
                let kind = match o.value {
                    0 => {
                        let size = self.vstate[v].posts.ottava.take().unwrap_or(8);
                        DirKind::OctaveShift("stop", size)
                    }
                    n => {
                        let size = match n.unsigned_abs() {
                            1 => 8,
                            2 => 15,
                            _ => 22,
                        };
                        self.vstate[v].posts.ottava = Some(size);
                        DirKind::OctaveShift(if n > 0 { "down" } else { "up" }, size)
                    }
                };
                let placement = match &kind {
                    DirKind::OctaveShift("up", _) => "below",
                    _ => "above",
                };
                self.timed_dir(
                    ctx,
                    t,
                    DirEv {
                        kind,
                        placement: Some(placement),
                        src: None,
                        tag: None,
                    },
                );
                Ok(t)
            }
            Item::Change(c) => {
                if c.context == "Staff" {
                    let v = self.ensure_voice(ctx);
                    let part = self.tl.voices[v].part;
                    let target = self.tl.parts[part]
                        .staves
                        .iter()
                        .copied()
                        .find(|s| self.tl.staves[*s].name.as_deref() == Some(c.to.as_str()));
                    if let Some(s) = target {
                        self.vstate[v].cur_staff = s;
                    }
                    // The staff may be created later (LilyPond resolves it while playing).
                    self.vstate[v].change_to = Some(c.to.clone());
                }
                Ok(t)
            }
            Item::Mark(_) => {
                self.auto_mark(ctx, t, None);
                Ok(t)
            }
            Item::Command(c) => {
                self.command(&c.name, ctx, t)?;
                Ok(t)
            }
            Item::Transposition(tr) => {
                let p = spitch(&tr.pitch);
                let iv = Interval::between(
                    SPitch {
                        step: 0,
                        alter: 0,
                        octave: 4,
                    },
                    p,
                );
                let oct = iv.steps / 7;
                let tr = Transp {
                    diatonic: iv.steps - 7 * oct,
                    chromatic: iv.halves / 2 - 12 * oct,
                    octave: oct,
                };
                let s = self.attr_staff(ctx);
                let seq = self.next_seq();
                self.tl.staves[s].transpositions.push((t, seq, tr));
                if let Item::Transposition(x) = item {
                    self.note_src(seq, addr(x));
                }
                Ok(t)
            }
            Item::Verbatim(v) if v.kind == "chord" || v.kind == "figure" => {
                self.mode_verbatim(v, ctx, t)
            }
            Item::Verbatim(v) if v.kind == "voicing_relative" => Err(ExportError::unsupported(
                "\\invertChords, \\dropNote and \\raiseNote inside \\relative are not supported",
            )),
            Item::Verbatim(v) => {
                self.verbatim(&v.kind, &v.lily, ctx, t)?;
                Ok(t)
            }
            Item::BarRef(b) => {
                let Some(bar) = self
                    .bars
                    .get(&(b.stream.as_str(), b.label.as_str()))
                    .copied()
                else {
                    // `fl.3 = \fl.1`: a dotted name the model keeps as a plain assignment.
                    let name = format!("{}.{}", b.stream, b.label);
                    let Some(value) = self.vars.get(name.as_str()).copied() else {
                        return Err(ExportError::unsupported("reference to an undefined bar"));
                    };
                    return self.walk(value, ctx, t);
                };
                match bar {
                    Bar::Structured(sb) => {
                        let items: Vec<&'a Item> = sb.items.iter().collect();
                        let mut c2 = ctx.clone();
                        if sb.mode.is_some() {
                            c2.drum = true;
                        }
                        let end = self.walk_list(&items, &mut c2, t)?;
                        self.adopt(ctx, &c2);
                        Ok(end)
                    }
                    Bar::TextOnly(_) => {
                        // The export parse read its text; the model keeps it as text only.
                        let Some(music) = self
                            .text_music
                            .get(&(b.stream.as_str(), b.label.as_str()))
                            .copied()
                        else {
                            return Err(ExportError::unsupported(
                                "a text-only bar whose text is not readable music",
                            ));
                        };
                        let items: Vec<&'a Item> = music.iter().collect();
                        let mut c2 = ctx.clone();
                        let end = self.walk_list(&items, &mut c2, t)?;
                        self.adopt(ctx, &c2);
                        Ok(end)
                    }
                }
            }
            Item::Ref(r) => {
                let Some(value) = self.vars.get(r.name.as_str()).copied() else {
                    return Err(ExportError::unsupported(
                        "reference to an undefined variable",
                    ));
                };
                self.walk(value, ctx, t)
            }
            Item::Context(c) => self.context(c, ctx, t),
            Item::Repeat(r) => self.repeat(r, ctx, t),
            Item::Lyrics(l) => {
                // Lyrics outside \lyricsto and \addlyrics: aligned by their own durations.
                let mut syl = Vec::new();
                collect_syllables_items(&l.items, &mut syl)?;
                self.lyric_lines.push(LyricLine {
                    target: LyricTarget::Timed {
                        staff: self.last_staff,
                        start: t,
                    },
                    syllables: syl,
                    prefer: None,
                    graces: false,
                });
                Ok(t)
            }
            Item::Lyricsto(l) => {
                let mut syl = Vec::new();
                self.collect_syllables(&l.music, &mut syl, 0)?;
                self.lyric_lines.push(LyricLine {
                    target: LyricTarget::Named(l.voice.clone()),
                    syllables: syl,
                    prefer: None,
                    graces: false,
                });
                Ok(t)
            }
            Item::Addlyrics(_) => Ok(t),
            Item::Mode(m) => {
                let mut c2 = ctx.clone();
                c2.drum = matches!(
                    m.mode,
                    ariolos_score::model::ModeKind::Drummode
                        | ariolos_score::model::ModeKind::Drums
                );
                let end = self.walk(&m.music, &mut c2, t)?;
                self.adopt(ctx, &c2);
                Ok(end)
            }
        }
    }

    fn attr_part(&mut self, ctx: &mut Ctx) -> PartId {
        let s = self.attr_staff(ctx);
        self.tl.staves[s].part
    }

    fn record_staff_command(&mut self, seq: usize, voice: Option<VoiceId>) {
        if let Some(v) = voice {
            self.tl
                .staff_command_positions
                .insert(seq, (v, self.tl.voices[v].events.len()));
        }
    }

    fn timed_dir(&mut self, ctx: &mut Ctx, t: Q, dir: DirEv) {
        if ctx.staff.is_none() && ctx.voice.is_none() && ctx.multi.is_none() {
            // Score-level marks (`<< \global \new Staff .. >>`) create no staff in
            // LilyPond; they go to the first staff once the score is walked.
            let seq = self.next_seq();
            self.orphan_dirs.push((t, dir, seq));
            return;
        }
        let staff = self.attr_staff(ctx);
        let part = self.tl.staves[staff].part;
        let seq = self.next_seq();
        if matches!(dir.kind, DirKind::OctaveShift(..)) {
            self.record_staff_command(seq, ctx.voice);
        }
        self.tl.parts[part].dirs.push(TimedDir {
            dir,
            anchor: Anchor::Time {
                staff,
                voice: ctx.voice,
                at: t,
            },
            seq,
        });
    }

    /// `\mark \default` or `\mark #n`: lettered later, in time order per part.
    fn auto_mark(&mut self, ctx: &mut Ctx, t: Q, number: Option<u32>) {
        self.timed_dir(
            ctx,
            t,
            DirEv {
                kind: DirKind::MarkAuto(number),
                placement: Some("above"),
                src: None,
                tag: None,
            },
        );
    }

    fn mark(&mut self, ctx: &mut Ctx, t: Q, text: String, bold: bool) {
        self.timed_dir(
            ctx,
            t,
            DirEv {
                kind: DirKind::Rehearsal { text, bold },
                placement: Some("above"),
                src: None,
                tag: None,
            },
        );
    }

    fn note_src(&mut self, seq: usize, address: usize) {
        if let Some(o) = self.anchors.get(&address) {
            self.tl.srcs.insert(seq, *o);
        }
    }

    /// A `\time` restarts the beaming rule (with `\time 2,2,3 7/8`'s beat structure).
    fn beat_rule(&mut self, t: Q, rule: BeatRule) {
        if self.tl.beat_rules.is_empty() && rule == BeatRule::default() {
            return;
        }
        if self.tl.beat_rule_at(t) == Some(&rule)
            && self.tl.beat_rules.iter().any(|(m, _, _)| *m == t)
        {
            return;
        }
        let seq = self.next_seq();
        self.tl.beat_rules.push((t, seq, rule));
    }

    /// `\set Timing.beatStructure`, `beatBase` or `beamExceptions` (only the empty list is
    /// read) change the rule in force.
    fn set_beat_property(&mut self, name: &str, value: &str, t: Q) {
        let mut rule = self.tl.beat_rule_at(t).cloned().unwrap_or_default();
        match name {
            // A list (`#'(2 2 3)` or `2,2,3`); a bare number is no beat structure.
            "beatStructure" => match number_list(value).filter(|_| value.contains(['(', ','])) {
                Some(list) => rule.structure = Some(list),
                None => return,
            },
            // `beatBase = #1/8`; LilyPond 2.24's `baseMoment = #(ly:make-moment 1/8)`.
            "beatBase" | "baseMoment" => {
                let v = value.trim().trim_start_matches('#');
                let v = match v.strip_prefix("(ly:make-moment") {
                    Some(m) => m.trim_end().strip_suffix(')').unwrap_or(m).trim(),
                    None => v,
                };
                let v = v.replacen(' ', "/", 1);
                let Some(q) = v.split_once('/').and_then(|(n, d)| {
                    let (n, d) = (
                        n.trim().parse::<i128>().ok()?,
                        d.trim().parse::<i128>().ok()?,
                    );
                    (n > 0 && d > 0 && d <= 1024).then(|| Q::new(n, d).ok())?
                }) else {
                    return;
                };
                rule.base = Some(q);
            }
            "beamExceptions" => match notation::parse_exceptions_alist(value) {
                Some(list) => rule.exceptions = Some(list),
                None => return,
            },
            _ => return,
        }
        let seq = self.next_seq();
        self.tl.beat_rules.push((t, seq, rule));
    }

    fn time(&mut self, value: &str, _ctx: &mut Ctx, t: Q) -> R<Option<usize>> {
        let Some((n, d)) = value.split_once('/') else {
            return Err(ExportError::unsupported("unreadable time signature"));
        };
        let (Ok(num), Ok(den)) = (n.trim().parse::<u32>(), d.trim().parse::<u32>()) else {
            return Err(ExportError::unsupported("unreadable time signature"));
        };
        if num == 0 || num > 1000 || !den.is_power_of_two() || den > 1024 {
            return Err(ExportError::unsupported("unsupported time signature"));
        }
        let sig = TimeSig {
            num,
            den,
            numeric: self.numeric_time,
        };
        if !self.tl.times.iter().any(|(m, _, s)| *m == t && *s == sig) {
            let seq = self.next_seq();
            self.tl.times.push((t, seq, sig));
            return Ok(Some(seq));
        }
        Ok(None)
    }

    fn barline(&mut self, value: &str, t: Q) {
        let seq = self.next_seq();
        match value {
            ".|:" | "[|:" | ".|:-||" | ".|:-|" => {
                self.tl.repeats.push((t, seq, RepeatEv::Forward));
                self.tl.manual_repeats.push(seq);
            }
            ":|." | ":|]" | ":|" => {
                self.tl.repeats.push((t, seq, RepeatEv::Backward(None)));
                self.tl.manual_repeats.push(seq);
            }
            ":..:" | ":|.|:" | ":|.:" | ":|][|:" => {
                self.tl.repeats.push((t, seq, RepeatEv::Backward(None)));
                self.tl.manual_repeats.push(seq);
                let seq = self.next_seq();
                self.tl.repeats.push((t, seq, RepeatEv::Forward));
                self.tl.manual_repeats.push(seq);
            }
            _ => {
                if !self.tl.barlines.iter().any(|(m, v)| *m == t && v == value) {
                    self.tl.barlines.push((t, value.to_string()));
                }
            }
        }
    }

    fn command(&mut self, name: &str, ctx: &mut Ctx, t: Q) -> R<()> {
        match name {
            // LilyPond's voice styles: stems up in voices one and three, down in two and four.
            "voiceOne" | "voiceThree" => {
                let v = self.ensure_voice(ctx);
                self.vstate[v].stem = Some(Dir::Up);
                self.vstate[v].script_dir = Some(Dir::Up);
            }
            "voiceTwo" | "voiceFour" => {
                let v = self.ensure_voice(ctx);
                self.vstate[v].stem = Some(Dir::Down);
                self.vstate[v].script_dir = Some(Dir::Down);
            }
            "oneVoice" => {
                let v = self.ensure_voice(ctx);
                self.vstate[v].stem = None;
                self.vstate[v].script_dir = None;
            }
            "stemUp" | "stemDown" | "stemNeutral" => {
                let v = self.ensure_voice(ctx);
                self.vstate[v].stem = match name {
                    "stemUp" => Some(Dir::Up),
                    "stemDown" => Some(Dir::Down),
                    _ => None,
                };
            }
            "autoBeamOff" | "autoBeamOn" => {
                let v = self.ensure_voice(ctx);
                self.vstate[v].auto_beam = name == "autoBeamOn";
            }
            // `\set melismaBusy`: notes from here on hold the lyric melisma.
            "melisma" | "melismaEnd" => {
                let v = self.ensure_voice(ctx);
                self.vstate[v].posts.marks.melisma = name == "melisma";
            }
            "dynamicUp" | "dynamicDown" | "dynamicNeutral" => {
                let v = self.ensure_voice(ctx);
                self.vstate[v].posts.dynamic_dir = match name {
                    "dynamicUp" => Some(Dir::Up),
                    "dynamicDown" => Some(Dir::Down),
                    _ => None,
                };
            }
            "textSpannerUp" | "textSpannerDown" | "textSpannerNeutral" => {
                let v = self.ensure_voice(ctx);
                self.vstate[v].posts.span_dir = match name {
                    "textSpannerUp" => Some(Dir::Up),
                    "textSpannerDown" => Some(Dir::Down),
                    _ => None,
                };
            }
            "breathe" | "caesura" => {
                if let Some(v) = ctx.voice {
                    if let Some(e) = self.tl.voices[v].events.last_mut() {
                        e.marks.push(if name == "caesura" {
                            Mark::Caesura
                        } else {
                            Mark::Breath
                        });
                    }
                }
            }
            n if self.mark_command(n, ctx) => {}
            "numericTimeSignature" => self.numeric_time = true,
            "defaultTimeSignature" => self.numeric_time = false,
            "cadenzaOn" | "cadenzaOff" => {
                let on = name == "cadenzaOn";
                if !self.tl.cadenza_marks.contains(&(t, on)) && self.tl.cadenza_marks.len() < 4096 {
                    self.tl.cadenza_marks.push((t, on));
                }
            }
            "compressEmptyMeasures" | "compressFullBarRests" => self.tl.compress.push((t, true)),
            "expandEmptyMeasures" | "expandFullBarRests" => self.tl.compress.push((t, false)),
            "break" | "pageBreak" => {
                let page = name == "pageBreak";
                match self.tl.breaks.iter_mut().find(|(m, _)| *m == t) {
                    Some(b) => b.1 |= page,
                    None => self.tl.breaks.push((t, page)),
                }
            }
            "section" => self.barline("||", t),
            "fine" => {
                self.barline("|.", t);
                self.fines.push(t);
                // Printed and played only before more music and with a D.C. or D.S.
                // (`finish_form`); below the staff, as the engraver prints it.
                let seq = self.form_dir(
                    ctx,
                    t,
                    None,
                    Some("Fine".to_string()),
                    vec![("fine", "yes".to_string())],
                    true,
                );
                self.place_below(seq);
            }
            _ => {}
        }
        Ok(())
    }

    /// Applies a mark setting to the voice in hand, or to the staff when no voice runs
    /// (`staff`: a Staff property such as `pedalSustainStyle`, also for every voice there).
    fn mark_setting(&mut self, ctx: &mut Ctx, staff: bool, f: impl Fn(&mut posts::MarkState)) {
        match (ctx.voice, staff) {
            (Some(v), false) => f(&mut self.vstate[v].posts.marks),
            _ => {
                let s = self.attr_staff(ctx);
                f(self.staff_marks.entry(s).or_default());
                for vs in self.vstate.iter_mut().filter(|vs| vs.cur_staff == s) {
                    f(&mut vs.posts.marks);
                }
            }
        }
    }

    /// `\set` / `\unset` of the properties that shape marks: text crescendos, pedal styles,
    /// `connectArpeggios`. `value` is `None` for `\unset`.
    fn set_mark_property(
        &mut self,
        lily: &str,
        name: &str,
        value: Option<&str>,
        ctx: &mut Ctx,
        t: Q,
    ) {
        // The context named before the property (`\set Staff.x`), if any.
        let head = lily.split_once('=').map_or(lily, |(h, _)| h);
        let path = head
            .trim()
            .trim_start_matches("\\once")
            .trim()
            .trim_start_matches("\\set")
            .trim_start_matches("\\unset")
            .trim();
        let context = path.split_once('.').map(|(c, _)| c.trim());
        let staff_level = context.is_some_and(|c| c != "Voice" && c != "DrumVoice");
        let words = |v: Option<&str>| -> Option<Vec<TextRun>> {
            let v = v?;
            let runs = text::header_value(v)?;
            Some(
                runs.into_iter()
                    .map(|r| TextRun { italic: true, ..r })
                    .collect(),
            )
        };
        let fallback = |s: &str| {
            vec![TextRun {
                text: s.to_string(),
                italic: true,
                bold: false,
            }]
        };
        let is_text = value.is_some_and(|v| v.trim_start_matches(['#', '\'']) == "text");
        match name {
            "crescendoText" => {
                let w = words(value);
                self.mark_setting(ctx, staff_level, |m| {
                    m.cresc_words = w.clone();
                    if m.cresc_text.is_some() {
                        m.cresc_text = Some(w.clone().unwrap_or_else(|| fallback("cresc.")));
                    }
                });
            }
            "decrescendoText" => {
                let w = words(value);
                self.mark_setting(ctx, staff_level, |m| {
                    m.decresc_words = w.clone();
                    if m.decresc_text.is_some() {
                        m.decresc_text = Some(w.clone().unwrap_or_else(|| fallback("decresc.")));
                    }
                });
            }
            "crescendoSpanner" => self.mark_setting(ctx, staff_level, |m| {
                m.cresc_text =
                    is_text.then(|| m.cresc_words.clone().unwrap_or_else(|| fallback("cresc.")));
            }),
            "decrescendoSpanner" => self.mark_setting(ctx, staff_level, |m| {
                m.decresc_text = is_text.then(|| {
                    m.decresc_words
                        .clone()
                        .unwrap_or_else(|| fallback("decresc."))
                });
            }),
            // Staff properties: a setting in a Voice is not seen by the staff's pedals.
            "pedalSustainStyle" | "pedalSostenutoStyle" | "pedalUnaCordaStyle" if staff_level => {
                // `None`: unset, the pedal's default.
                let style = match value.map(|v| v.trim_start_matches(['#', '\''])) {
                    Some("bracket") => Some(PedalStyle::Bracket),
                    Some("mixed") => Some(PedalStyle::Mixed),
                    Some("text") => Some(PedalStyle::Text),
                    None => None,
                    Some(_) => return,
                };
                self.mark_setting(ctx, true, |m| match name {
                    "pedalSustainStyle" => m.sustain_style = style.unwrap_or_default(),
                    "pedalSostenutoStyle" => m.sostenuto_style = style,
                    _ => m.una_corda_style = style,
                });
            }
            "connectArpeggios" => {
                let part = match (ctx.staff, ctx.voice, ctx.multi) {
                    (None, None, Some(p)) => p,
                    _ => self.attr_part(ctx),
                };
                let on = value.is_some_and(|v| v.trim() == "##t");
                let list = self.connect_arpeggios.entry(part).or_default();
                if list.len() < 256 {
                    list.push((t, on));
                }
            }
            "melismaBusyProperties" => {
                if let Some(busy) = crate::lyrics::melisma_busy(value) {
                    self.mark_setting(ctx, staff_level, |m| m.melisma_busy = busy);
                }
            }
            "melismaBusy" => {
                let on = value.is_some_and(|v| v.trim() == "##t");
                self.mark_setting(ctx, staff_level, |m| m.melisma = on);
            }
            _ => {}
        }
    }

    /// Commands that set how later marks print: arpeggio style, text crescendos, note heads,
    /// pitched trills. False for any other command.
    fn mark_command(&mut self, name: &str, ctx: &mut Ctx) -> bool {
        use posts::MarkState as M;
        let text = |s: &str| {
            Some(vec![TextRun {
                text: s.to_string(),
                italic: true,
                bold: false,
            }])
        };
        let arp = |style: ArpeggioStyle| move |m: &mut M| m.arpeggio = style;
        let head = |h: Option<Notehead>| move |m: &mut M| m.notehead = h;
        match name {
            "arpeggioArrowUp" => self.mark_setting(ctx, false, arp(ArpeggioStyle::Up)),
            "arpeggioArrowDown" => self.mark_setting(ctx, false, arp(ArpeggioStyle::Down)),
            "arpeggioNormal" => self.mark_setting(ctx, false, arp(ArpeggioStyle::Normal)),
            "arpeggioBracket" => self.mark_setting(ctx, false, arp(ArpeggioStyle::Bracket)),
            // `\set crescendoText = "cresc."  \set crescendoSpanner = #'text` and kin.
            "crescTextCresc" => self.mark_setting(ctx, false, |m| {
                m.cresc_words = text("cresc.");
                m.cresc_text = text("cresc.");
            }),
            "dimTextDecresc" | "dimTextDecr" | "dimTextDim" => {
                let word = match name {
                    "dimTextDecresc" => "decresc.",
                    "dimTextDecr" => "decr.",
                    _ => "dim.",
                };
                self.mark_setting(ctx, false, |m| {
                    m.decresc_words = text(word);
                    m.decresc_text = text(word);
                })
            }
            "crescHairpin" => self.mark_setting(ctx, false, |m| {
                m.cresc_text = None;
                m.cresc_words = None;
            }),
            "dimHairpin" => self.mark_setting(ctx, false, |m| {
                m.decresc_text = None;
                m.decresc_words = None;
            }),
            // LilyPond's palm mute head is the triangle of the `do` shape.
            "palmMuteOn" => self.mark_setting(ctx, false, head(Some(Notehead::shape("triangle")))),
            "deadNotesOn" | "xNotesOn" => {
                self.mark_setting(ctx, false, head(Some(Notehead::shape("x"))))
            }
            "harmonicsOn" => self.mark_setting(ctx, false, head(Some(Notehead::HARMONIC))),
            "palmMuteOff" | "deadNotesOff" | "xNotesOff" | "harmonicsOff" => {
                self.mark_setting(ctx, false, head(None))
            }
            // Slash heads without accidentals (pitches are not squashed: the Voice has no
            // Pitch_squash_engraver by default).
            "improvisationOn" => self.mark_setting(ctx, false, |m| {
                m.notehead = Some(Notehead::shape("slash"));
                m.improvisation = true;
            }),
            "improvisationOff" => self.mark_setting(ctx, false, |m| {
                m.notehead = None;
                m.improvisation = false;
            }),
            "deadNote" | "xNote" => {
                self.mark_setting(ctx, false, |m| m.notehead_once = Some(Notehead::shape("x")))
            }
            "palmMute" => self.mark_setting(ctx, false, |m| {
                m.notehead_once = Some(Notehead::shape("triangle"))
            }),
            "parenthesize" => self.mark_setting(ctx, false, |m| m.parens_once = true),
            "pitchedTrill" => {
                let v = self.ensure_voice(ctx);
                self.vstate[v].pitched_trill = PitchedTrill::Main;
            }
            _ => return false,
        }
        true
    }

    fn verbatim(&mut self, kind: &str, lily: &str, ctx: &mut Ctx, t: Q) -> R<()> {
        match kind {
            // A chord the parser left as text: read as notes it would lose some of them. A
            // command glued to it (`\grace<\xNote c'' e''>8`) leads the text.
            "other" if chord_text(lily) => {
                return Err(ExportError::unsupported(
                    "a chord holds a mark the converter cannot read",
                ));
            }
            k if k.starts_with("set:") => {
                let name = &k[4..];
                if let Some((_, value)) = lily.split_once('=') {
                    // `\set PianoStaff.instrumentName` before the group's staves names the
                    // group's part and creates no staff.
                    let part = match (ctx.staff, ctx.voice, ctx.multi) {
                        (None, None, Some(p)) => p,
                        _ => self.attr_part(ctx),
                    };
                    // Instrument names and sounds are read by the staff: LilyPond ignores
                    // them set in a voice (`\set midiInstrument` without a context).
                    let context = lily
                        .split_once("set")
                        .and_then(|(_, r)| r.trim_start().split_once('.'))
                        .map(|(c, _)| c.trim())
                        .filter(|c| !c.contains(char::is_whitespace));
                    if context.is_some_and(|c| !c.ends_with("Voice")) {
                        self.set_property_at(part, name, value.trim(), t);
                    }
                    self.set_beat_property(name, value, t);
                }
                if name == "skipBars" {
                    self.tl.compress.push((t, lily.contains("##t")));
                }
                if name == "extraNatural" && !lily.contains("\\once") {
                    // Read by the staff's accidentals: a Score or Staff setting counts (one in
                    // a voice does not reach the staff; group contexts are not modelled).
                    let on = (!lily.contains("\\unset")).then(|| !lily.contains("##f"));
                    let context = lily
                        .split_once("set")
                        .and_then(|(_, r)| r.trim_start().split_once('.'))
                        .map(|(c, _)| c.trim());
                    let scope = match context {
                        Some("Score") => Some(None),
                        Some("Staff" | "DrumStaff") => Some(Some(self.attr_staff(ctx))),
                        _ => None,
                    };
                    if let Some(scope) = scope.filter(|_| self.tl.extra_natural.len() < 4096) {
                        self.tl.extra_natural.push((t, scope, on));
                    }
                }
                let value = lily.split_once('=').map(|(_, v)| v.trim());
                self.set_mark_property(lily, name, value, ctx, t);
            }
            // `\bendAfter #-4` after a note: a fall (a doit when it bends upwards).
            "bend" => {
                let amount = lily.trim().trim_start_matches("\\bendAfter").trim();
                let amount = amount.trim_start_matches('#').trim_start_matches('+');
                if let (Some(v), Ok(a)) = (ctx.voice, amount.parse::<f64>()) {
                    if let Some(e) = self.tl.voices[v].events.last_mut() {
                        if a != 0.0 {
                            e.marks.push(Mark::Articulation(if a < 0.0 {
                                "falloff"
                            } else {
                                "doit"
                            }));
                        }
                    }
                }
            }
            "mark" => self.verbatim_mark(lily, ctx, t),
            // Counted once the score is walked (`finish_signs`).
            "segno" | "coda" => {
                let sign = if kind == "segno" {
                    FormSign::Segno
                } else {
                    FormSign::Coda
                };
                let words: Vec<&str> = lily.split_whitespace().collect();
                let number = words.get(1).and_then(|n| n.parse::<u32>().ok());
                self.timed_dir(
                    ctx,
                    t,
                    DirEv {
                        kind: DirKind::Signs {
                            sign,
                            count: 1,
                            end: sign == FormSign::Coda,
                        },
                        placement: Some("above"),
                        src: None,
                        tag: None,
                    },
                );
                self.signs.push((self.seq, t, sign, number));
            }
            "text_mark" | "section_label" | "jump" => {
                let rest = lily
                    .trim_start_matches("\\textEndMark")
                    .trim_start_matches("\\textMark")
                    .trim_start_matches("\\sectionLabel")
                    .trim_start_matches("\\jump")
                    .trim();
                let (runs, _) = if rest.starts_with('"') {
                    (
                        vec![TextRun {
                            text: text::unquote(rest),
                            italic: false,
                            bold: false,
                        }],
                        Vec::new(),
                    )
                } else {
                    text::markup_runs(rest)
                };
                if runs.is_empty() {
                    return Ok(());
                }
                let jump = kind == "jump";
                let end_mark = jump || lily.trim_start().starts_with("\\textEndMark");
                let text_mark = !end_mark && kind == "text_mark";
                let kind = if end_mark {
                    // A text instruction naming a da capo is played as one.
                    let all: String = runs.iter().map(|r| r.text.as_str()).collect();
                    let sound = if all.contains("D.C.") || all.to_lowercase().contains("da capo") {
                        vec![("dacapo", "yes".to_string())]
                    } else {
                        Vec::new()
                    };
                    DirKind::Form {
                        sign: None,
                        words: runs,
                        sound,
                        end: true,
                    }
                } else if text_mark {
                    // A bar mark is printed only: a form direction, which the
                    // playback does not read as words ("rit.", "cresc.", "pizz."), written
                    // once per part like the other bar marks.
                    DirKind::Form {
                        sign: None,
                        words: runs,
                        sound: Vec::new(),
                        end: false,
                    }
                } else {
                    DirKind::Words(runs)
                };
                // A jump stands below the staff, as the engraver prints it (LilyPond's
                // JumpScript).
                let placement = if jump { "below" } else { "above" };
                self.timed_dir(
                    ctx,
                    t,
                    DirEv {
                        kind,
                        placement: Some(placement),
                        src: None,
                        tag: None,
                    },
                );
            }
            "after" => self.after(lily, ctx, t)?,
            // `\tweak Accidental.stencil ##f cs'4`: the next note's sign only.
            "tweak" if accidental_hidden(lily).is_some_and(|(_, hidden, _)| hidden) => {
                self.mark_setting(ctx, false, |m| m.hide_accidental_once = true);
            }
            "override" => {
                if let Some((once, hide, staff)) = accidental_hidden(lily) {
                    self.mark_setting(ctx, staff, |m| {
                        if once {
                            m.hide_accidental_once = hide;
                        } else {
                            m.hide_accidental = hide;
                        }
                    });
                }
                if let Some((once, head, staff)) = notehead_style(lily) {
                    self.mark_setting(ctx, staff, |m| {
                        if once {
                            m.notehead_once = head;
                        } else {
                            m.notehead = head;
                        }
                    });
                }
                if let Some((once, on, staff)) = circled_tip(lily) {
                    self.mark_setting(ctx, staff, |m| {
                        if once {
                            m.circled_once = on;
                        } else {
                            m.circled_tip = on;
                        }
                    });
                }
                match span_text(lily) {
                    // `\once`: the next span only.
                    Some((words, right, true)) => match ctx.voice {
                        Some(v) => self.vstate[v].posts.span_once.set(right, words),
                        None => {
                            let s = self.attr_staff(ctx);
                            self.span_once.entry(s).or_default().set(right, words);
                        }
                    },
                    Some((words, right, false)) => {
                        let s = self.attr_staff(ctx);
                        if let Some(v) = ctx.voice {
                            self.vstate[v].posts.span_text.set(right, words.clone());
                        }
                        self.span_text.entry(s).or_default().set(right, words);
                    }
                    None => {}
                }
            }
            "time" | "time_grouping" => {
                if let Some(frac) = lily.split_whitespace().last() {
                    // `\time 2,2,3 7/8` (or the older `#'(2 2 3)`): the beat structure.
                    let between = lily
                        .trim_start()
                        .trim_start_matches("\\time")
                        .trim_end()
                        .trim_end_matches(frac);
                    let structure = number_list(between);
                    self.beat_rule(
                        t,
                        BeatRule {
                            structure,
                            ..BeatRule::default()
                        },
                    );
                    self.time(frac, ctx, t)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn verbatim_mark(&mut self, lily: &str, ctx: &mut Ctx, t: Q) {
        let rest = lily.trim().trim_start_matches("\\mark").trim();
        if let Some(num) = rest.strip_prefix('#') {
            if let Ok(n) = num.trim().parse::<u32>() {
                self.auto_mark(ctx, t, Some(n));
                return;
            }
        }
        if rest.starts_with('"') {
            self.mark(ctx, t, text::unquote(rest), false);
            return;
        }
        let (runs, glyphs) = text::markup_runs(rest);
        if glyphs.iter().any(|g| g.contains("segno")) {
            self.timed_dir(
                ctx,
                t,
                DirEv {
                    kind: DirKind::Segno,
                    placement: Some("above"),
                    src: None,
                    tag: None,
                },
            );
            return;
        }
        if glyphs.iter().any(|g| g.contains("coda")) {
            self.timed_dir(
                ctx,
                t,
                DirEv {
                    kind: DirKind::Coda,
                    placement: Some("above"),
                    src: None,
                    tag: None,
                },
            );
            return;
        }
        if let Some(first) = runs.first() {
            let text = runs
                .iter()
                .map(|r| r.text.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            self.mark(ctx, t, text, first.bold);
        }
    }

    fn after(&mut self, lily: &str, ctx: &mut Ctx, t: Q) -> R<()> {
        let rest = lily.trim().trim_start_matches("\\after").trim();
        let mut parts = rest.splitn(2, char::is_whitespace);
        let dur_text = parts.next().unwrap_or("");
        let post_text = parts.next().unwrap_or("").trim();
        let Some(dur) = parse_duration_text(dur_text) else {
            return Ok(());
        };
        let Some(post) = self
            .verbatim_post(post_text, 0)
            .or_else(|| parse_post_text(post_text))
        else {
            return Ok(());
        };
        let at = t.add(dur_len(&dur)?.mul(ctx.scale)?)?;
        let v = self.ensure_voice(ctx);
        let staff = self.vstate[v].cur_staff;
        if posts::is_note_script(&post) {
            if self.vstate[v].delayed.len() < 64 {
                self.vstate[v].delayed.push((at, post));
            }
            return Ok(());
        }
        if matches!(post, Post::Hairpin { .. } | Post::Dynamic { .. }) {
            if self.vstate[v].delayed_dirs.len() < 64 {
                self.vstate[v].delayed_dirs.push((at, staff, post));
            }
            return Ok(());
        }
        self.timed_post_dirs(v, staff, at, &post);
        Ok(())
    }

    fn timed_post_dirs(&mut self, v: VoiceId, staff: StaffId, at: Q, post: &Post) {
        let mut dirs = Vec::new();
        posts::timed_post(post, at, &mut self.vstate[v].posts, &mut dirs);
        let part = self.tl.voices[v].part;
        for d in dirs {
            let seq = self.next_seq();
            self.tl.parts[part].dirs.push(TimedDir {
                dir: d,
                anchor: Anchor::Time {
                    staff,
                    voice: Some(v),
                    at,
                },
                seq,
            });
        }
    }

    /// `\after` dynamics and hairpins due before `until` (all with `None`), in time order.
    fn flush_delayed_dirs(&mut self, v: VoiceId, until: Option<Q>) {
        let pending = std::mem::take(&mut self.vstate[v].delayed_dirs);
        let (mut due, keep): (Vec<_>, Vec<_>) = pending
            .into_iter()
            .partition(|(at, _, _)| until.is_none_or(|u| *at < u));
        self.vstate[v].delayed_dirs = keep;
        due.sort_by_key(|d| d.0);
        for (at, staff, post) in due {
            self.timed_post_dirs(v, staff, at, &post);
        }
    }

    // ---- events ------------------------------------------------------------------------------

    /// A post-event the parser kept as text, read as the post-event it stands for:
    /// `\finger "4-5"`, `\ped` where `ped = _\markup { .. }`, `^\fingerVar`.
    fn verbatim_post(&self, lily: &str, depth: usize) -> Option<Post> {
        let (dir, body) = split_dir(lily);
        if let Some(text) = finger_text(body) {
            return Some(Post::Fingering {
                value: ariolos_score::model::FingeringValue::Text(text),
                dir,
            });
        }
        if body.starts_with("\\markup") {
            return Some(Post::Markup {
                lily: body.to_string(),
                dir,
            });
        }
        // `\parenthesize \prall`: the post-event itself (the parentheses are not written).
        if let Some(rest) = body.strip_prefix("\\parenthesize") {
            if depth >= 4 || !rest.starts_with(char::is_whitespace) {
                return None;
            }
            let post = self
                .verbatim_post(rest, depth + 1)
                .or_else(|| parse_post_text(rest))?;
            return Some(with_dir(post, dir));
        }
        let name = body.strip_prefix('\\')?.trim_matches('"');
        if depth >= 4 || name.is_empty() || name.contains(char::is_whitespace) {
            return None;
        }
        let Some(Item::Verbatim(value)) = self.vars.get(name).copied() else {
            return None;
        };
        let post = self
            .verbatim_post(&value.lily, depth + 1)
            .or_else(|| parse_post_text(&value.lily))?;
        Some(with_dir(post, dir))
    }

    /// `posts` with the post-events kept as text read where possible.
    fn read_posts<'p>(&self, posts: &'p [Post]) -> std::borrow::Cow<'p, [Post]> {
        if !posts.iter().any(|p| matches!(p, Post::Verbatim { .. })) {
            return std::borrow::Cow::Borrowed(posts);
        }
        std::borrow::Cow::Owned(
            posts
                .iter()
                .map(|p| match p {
                    Post::Verbatim { lily } => {
                        self.verbatim_post(lily, 0).unwrap_or_else(|| p.clone())
                    }
                    other => other.clone(),
                })
                .collect(),
        )
    }

    fn push_event(&mut self, v: VoiceId, mut ev: Event, posts_list: &[Post]) -> R<()> {
        let read = self.read_posts(posts_list);
        let standalone = std::mem::take(&mut self.vstate[v].standalone);
        let joined: Vec<Post>;
        let posts_list = if standalone.is_empty() {
            &*read
        } else {
            joined = [standalone, read.into_owned()].concat();
            &joined[..]
        };
        self.events += 1;
        if self.events > MAX_EVENTS {
            return Err(ExportError::limit("the score has too many notes"));
        }
        let is_note = matches!(ev.kind, EvKind::Note(_));
        if is_note {
            if let Some(n) = self.vstate[v].grace_slur.take() {
                ev.marks.push(Mark::Slur(Side::Stop, n));
                ev.grace_slur = Some(Side::Stop);
            }
        }
        self.note_heads(v, &mut ev);
        posts::apply(&mut ev, posts_list, &mut self.vstate[v].posts);
        if is_note && ev.grace.is_none() && !self.vstate[v].delayed.is_empty() {
            self.apply_delayed(v, &mut ev)?;
        }
        if ev.grace.is_none() && !self.vstate[v].delayed_dirs.is_empty() {
            let end = ev.onset.add(ev.dur)?;
            self.flush_delayed_dirs(v, Some(if end > ev.onset { end } else { ev.onset }));
        }
        // A `\once` override lasts one moment.
        self.vstate[v].posts.marks.circled_once = false;
        if let Some(side) = self.vstate[v].script_dir {
            for m in &mut ev.marks {
                if let Mark::Fermata(d @ None, _) = m {
                    *d = Some(side);
                }
            }
        }
        self.connect_marks(v, &mut ev);
        if matches!(ev.kind, EvKind::Note(_)) && ev.grace.is_none() {
            let pt = &mut self.vstate[v].pitched_trill;
            *pt = match *pt {
                PitchedTrill::Main => PitchedTrill::Aux,
                _ => PitchedTrill::None,
            };
        }
        // A glissando ends on the next note.
        if self.vstate[v].posts.gliss_open && matches!(ev.kind, EvKind::Note(_)) {
            ev.marks.push(Mark::Glissando(Side::Stop));
            self.vstate[v].posts.gliss_open = false;
        }
        if ev.marks.contains(&Mark::Glissando(Side::Start)) {
            self.vstate[v].posts.gliss_open = true;
        }
        self.created.push(v);
        self.tl.voices[v].events.push(ev);
        Ok(())
    }

    /// Note heads of `\palmMuteOn`, `\deadNotesOn` .., of a one-note `\deadNote`, and the
    /// parentheses of `\parenthesize` (for the next event only).
    fn note_heads(&mut self, v: VoiceId, ev: &mut Event) {
        let marks = &mut self.vstate[v].posts.marks;
        let parens = std::mem::take(&mut marks.parens_once);
        let hide = std::mem::take(&mut marks.hide_accidental_once) || marks.hide_accidental;
        let EvKind::Note(heads) = &mut ev.kind else {
            return;
        };
        let head = marks.notehead_once.take().or(marks.notehead);
        for h in heads.iter_mut() {
            h.parenthesized |= parens;
            if h.drum.is_none() {
                h.notehead = h.notehead.or(head);
                h.hide_accidental |= marks.improvisation || hide;
            }
        }
    }

    /// An arpeggio is drawn per staff unless its PianoStaff connects arpeggios there.
    fn connect_marks(&self, v: VoiceId, ev: &mut Event) {
        let part = self.tl.voices[v].part;
        let connected = self.connect_arpeggios.get(&part).and_then(|list| {
            list.iter()
                .filter(|(t, _)| *t <= ev.onset)
                .max_by_key(|(t, _)| *t)
                .map(|(_, c)| *c)
        });
        for m in &mut ev.marks {
            if let Mark::Arpeggiate(a) = m {
                a.per_staff = connected != Some(true);
            }
        }
    }

    /// `\after` marks whose moment falls in this note: a turn after its start becomes a
    /// delayed turn, other marks go to the note. Marks before the note are dropped.
    fn apply_delayed(&mut self, v: VoiceId, ev: &mut Event) -> R<()> {
        let end = ev.onset.add(ev.dur)?;
        let pending = std::mem::take(&mut self.vstate[v].delayed);
        for (at, post) in pending {
            if at < ev.onset {
                continue;
            }
            if at >= end && ev.dur > Q::ZERO {
                self.vstate[v].delayed.push((at, post));
                continue;
            }
            let delayed = match &post {
                Post::Articulation { name, .. } | Post::Command { name, .. } if at > ev.onset => {
                    match name.as_str() {
                        "turn" => Some("delayed-turn"),
                        "reverseturn" => Some("delayed-inverted-turn"),
                        _ => None,
                    }
                }
                _ => None,
            };
            match delayed {
                Some(name) => {
                    ev.marks.push(Mark::Ornament(name));
                    ev.turn_at = Some(at);
                }
                None => posts::apply(ev, std::slice::from_ref(&post), &mut self.vstate[v].posts),
            }
        }
        Ok(())
    }

    fn base_event(
        &mut self,
        v: VoiceId,
        ctx: &Ctx,
        t: Q,
        dur: &Duration,
        kind: EvKind,
    ) -> R<Event> {
        let notated = dur_len(dur)?;
        let length = notated.mul(ctx.scale)?;
        let actual = if ctx.grace.is_some() { Q::ZERO } else { length };
        Ok(Event {
            onset: t,
            dur: actual,
            kind,
            written: Some(written_of(dur)),
            tuplets: if ctx.grace.is_some() {
                Vec::new()
            } else {
                ctx.tuplets.clone()
            },
            grace: ctx.grace.map(|g| GraceInfo { length, ..g }),
            staff: self.vstate[v].cur_staff,
            staff_name: self.vstate[v].change_to.clone(),
            stem: self.vstate[v].stem,
            auto_beam: self.vstate[v].auto_beam,
            manual_beam: None,
            melisma_busy: self.vstate[v].posts.marks.melisma_busy,
            melisma: self.vstate[v].posts.marks.melisma,
            marks: Vec::new(),
            trill_dir: None,
            dirs: Vec::new(),
            dirs_after: Vec::new(),
            lyrics: Vec::new(),
            tie_post: false,
            slur_open: false,
            slur_close: false,
            grace_slur: None,
            slur_fixes: Vec::new(),
            src: None,
            notated,
            continuation: false,
            tremolo_beams: None,
            chord_repeat: false,
            turn_at: None,
        })
    }

    fn head(
        &self,
        p: &Pitch,
        acc: Option<ariolos_score::model::Accidental>,
        src: Option<usize>,
        ctx: &Ctx,
    ) -> R<Head> {
        let mut pitch = spitch(p);
        if let Some(iv) = ctx.transpose {
            pitch = pitch
                .transposed(iv)
                .ok_or_else(|| ExportError::unsupported("transposed pitch out of range"))?;
        }
        Ok(Head {
            pitch,
            accidental: acc.map(|a| match a {
                ariolos_score::model::Accidental::Force => AccMark::Force,
                ariolos_score::model::Accidental::Cautionary => AccMark::Cautionary,
            }),
            tie_post: false,
            tie_start: false,
            tie_stop: false,
            repeat_tie: false,
            repeat_tie_dir: None,
            let_ring: false,
            let_ring_dir: None,
            src,
            transposed: ctx.transpose.is_some(),
            fingerings: Vec::new(),
            parenthesized: false,
            tie_respelled: false,
            drum: None,
            notehead: None,
            harmonic: false,
            hide_accidental: false,
        })
    }

    fn advance(&self, ctx: &Ctx, t: Q, ev_dur: Q) -> R<Q> {
        if ctx.grace.is_some() {
            Ok(t)
        } else {
            t.add(ev_dur)
        }
    }

    fn note(&mut self, n: &Note, ctx: &mut Ctx, t: Q) -> R<Q> {
        let v = self.ensure_voice(ctx);
        // The auxiliary of `\pitchedTrill` is no note: it names the trill's upper note.
        if self.vstate[v].pitched_trill == PitchedTrill::Aux {
            self.vstate[v].pitched_trill = PitchedTrill::None;
            if let Some(p) = &n.pitch {
                let aux = self.head(p, None, None, ctx)?.pitch;
                if let Some(e) = self.tl.voices[v].events.last_mut() {
                    e.marks.push(Mark::TrillPitch(aux));
                }
                return Ok(t);
            }
        }
        let src = self
            .pending_src
            .take()
            .or_else(|| self.anchors.get(&addr(n)).copied());
        let (head, script) = match (&n.pitch, &n.drum) {
            (Some(p), _) => (self.head(p, n.accidental, src, ctx)?, None),
            (None, Some(d)) => drum_head(d, src)?,
            (None, None) => return Err(ExportError::model("a note without pitch")),
        };
        let mut ev = self.base_event(v, ctx, t, &n.dur, EvKind::Note(vec![head]))?;
        ev.src = src;
        if let Some(tr) = n.tremolo {
            ev.marks.push(Mark::Tremolo(
                TremoloKind::Single,
                tremolo_marks(tr, &ev.written),
            ));
        }
        let dur = ev.dur;
        match script {
            None => self.push_event(v, ev, n.post.as_deref().unwrap_or(&[]))?,
            Some(s) => {
                let mut all = vec![s];
                all.extend(n.post.iter().flatten().cloned());
                self.push_event(v, ev, &all)?;
            }
        }
        self.advance(ctx, t, dur)
    }

    fn chord(&mut self, c: &'a Chord, ctx: &mut Ctx, t: Q) -> R<Q> {
        let v = self.ensure_voice(ctx);
        let mut heads = Vec::new();
        let mut member_posts: Vec<&Post> = Vec::new();
        let mut scripts: Vec<Post> = Vec::new();
        for cn in &c.notes {
            let src = self.anchors.get(&addr(cn)).copied();
            let mut h = match (&cn.pitch, &cn.drum) {
                (Some(p), _) => self.head(p, cn.accidental, src, ctx)?,
                (None, Some(d)) => {
                    let (h, script) = drum_head(d, src)?;
                    scripts.extend(script.filter(|s| !scripts.contains(s)));
                    h
                }
                (None, None) => return Err(ExportError::model("a chord note without pitch")),
            };
            if let Some(pre) = &cn.pre {
                h.parenthesized = pre.iter().any(|x| x == "\\parenthesize");
                h.hide_accidental = pre
                    .iter()
                    .any(|x| accidental_hidden(x).is_some_and(|(_, hidden, _)| hidden));
            }
            h.transposed |= ctx.mode_notes;
            for post in cn.post.as_deref().unwrap_or(&[]) {
                // `\finger "3-4"` is kept as text; like `-3` it belongs to this member.
                let read = match post {
                    Post::Verbatim { lily } => self.verbatim_post(lily, 0),
                    _ => None,
                };
                if let Some(Post::Fingering { value, dir }) = read.as_ref().or(Some(post)) {
                    h.fingerings.push((posts::fingering_text(value), *dir));
                    continue;
                }
                match post {
                    Post::Tie { .. } => h.tie_post = true,
                    Post::Command { name, dir } | Post::Articulation { name, dir }
                        if name == "repeatTie" =>
                    {
                        h.repeat_tie = true;
                        h.repeat_tie_dir = *dir;
                    }
                    Post::Command { name, dir } | Post::Articulation { name, dir }
                        if name == "laissezVibrer" =>
                    {
                        h.let_ring = true;
                        h.let_ring_dir = *dir;
                    }
                    // The touched node of an artificial harmonic: this member only.
                    Post::Command { name, .. } | Post::Articulation { name, .. }
                        if name == "harmonic" && h.drum.is_none() =>
                    {
                        h.harmonic = true
                    }
                    other => member_posts.push(other),
                }
            }
            heads.push(h);
        }
        if heads.is_empty() {
            return self.spacing_like(&c.dur, false, ctx, t);
        }
        if !ctx.voicing.is_empty() {
            voice_heads(&mut heads, &ctx.voicing)?;
        }
        let any_src = heads.iter().any(|h| h.src.is_some());
        let mut ev = self.base_event(v, ctx, t, &c.dur, EvKind::Note(heads))?;
        ev.src = ev_src_of_chord(&ev);
        ev.chord_repeat = !any_src;
        if let Some(tr) = c.tremolo {
            ev.marks.push(Mark::Tremolo(
                TremoloKind::Single,
                tremolo_marks(tr, &ev.written),
            ));
        }
        let mut all: Vec<Post> = scripts;
        all.extend(member_posts.into_iter().cloned());
        all.extend(c.post.as_deref().unwrap_or(&[]).iter().cloned());
        let dur = ev.dur;
        self.push_event(v, ev, &all)?;
        self.advance(ctx, t, dur)
    }

    fn rest(&mut self, r: &'a Rest, ctx: &mut Ctx, t: Q) -> R<Q> {
        let v = self.ensure_voice(ctx);
        let pos = match &r.position {
            Some(p) => Some(self.head(p, None, None, ctx)?.pitch),
            None => None,
        };
        let mut ev = self.base_event(
            v,
            ctx,
            t,
            &r.dur,
            EvKind::Rest {
                pos,
                measure: false,
            },
        )?;
        ev.src = self.anchors.get(&addr(r)).copied();
        let dur = ev.dur;
        self.push_event(v, ev, r.post.as_deref().unwrap_or(&[]))?;
        self.advance(ctx, t, dur)
    }

    fn spacing(&mut self, s: &'a Spacing, measure: bool, ctx: &mut Ctx, t: Q) -> R<Q> {
        let v = self.ensure_voice(ctx);
        let kind = if measure {
            EvKind::Rest {
                pos: None,
                measure: true,
            }
        } else {
            EvKind::Skip
        };
        let mut ev = self.base_event(v, ctx, t, &s.dur, kind)?;
        ev.src = self.anchors.get(&addr(s)).copied();
        if measure {
            ev.written = None;
        }
        let dur = ev.dur;
        self.push_event(v, ev, s.post.as_deref().unwrap_or(&[]))?;
        self.advance(ctx, t, dur)
    }

    fn spacing_like(&mut self, d: &Duration, _measure: bool, ctx: &mut Ctx, t: Q) -> R<Q> {
        let v = self.ensure_voice(ctx);
        let ev = self.base_event(v, ctx, t, d, EvKind::Skip)?;
        let dur = ev.dur;
        self.push_event(v, ev, &[])?;
        self.advance(ctx, t, dur)
    }

    fn tuplet(&mut self, tp: &'a Tuplet, ctx: &mut Ctx, t: Q) -> R<Q> {
        let actual = tp.ratio[0].get();
        let normal = tp.ratio[1].get();
        let ratio = Q::new(i128::from(normal), i128::from(actual))?;
        let mut c2 = ctx.clone();
        c2.scale = ctx.scale.mul(ratio)?;
        // Inner tuplets are numbered relative to their parent: the stack is folded when
        // writing time-modification.
        let group_len = match &tp.span {
            Some(span) => Some(dur_len(span)?.mul(ctx.scale)?),
            None => None,
        };
        self.tuplet_ids += 1;
        let mut tref = TupletRef {
            id: self.tuplet_ids,
            actual,
            normal,
        };
        c2.tuplets.push(tref);
        let v = self.ensure_voice(ctx);
        c2.voice = Some(v);
        let mut cur = t;
        let mut group_start = t;
        for it in &tp.items {
            if let Some(gl) = group_len {
                if cur.sub(group_start)? >= gl && cur > group_start {
                    self.tuplet_ids += 1;
                    tref.id = self.tuplet_ids;
                    if let Some(last) = c2.tuplets.last_mut() {
                        *last = tref;
                    }
                    group_start = cur;
                }
            }
            let items = [it];
            cur = self.walk_list(&items, &mut c2, cur)?;
        }
        // Post-events after the closing brace attach to the tuplet's last event.
        if let Some(posts_list) = tp.post.as_deref() {
            let read = self.read_posts(posts_list);
            let st = &mut self.vstate[v].posts;
            if let Some(last) = self.tl.voices[v].events.last_mut() {
                posts::apply(last, &read, st);
            }
        }
        Ok(cur)
    }

    fn after_grace(&mut self, a: &'a AfterGrace, ctx: &mut Ctx, t: Q) -> R<Q> {
        let v = self.ensure_voice(ctx);
        let end = self.walk(&a.main, ctx, t)?;
        // The share of the main note before the graces: inline, else the variable
        // `afterGraceFraction`, else LilyPond's default 3/4.
        let given = a.fraction.or_else(|| {
            self.vars.get("afterGraceFraction").and_then(|v| match v {
                Item::Verbatim(x) => ariolos_score::parser::fraction_value(&x.lily),
                _ => None,
            })
        });
        let fraction = match given {
            Some([n, d]) if d > 0 && n >= 0 && n <= d => Q::new(i128::from(n), i128::from(d))?,
            _ => Q::new(3, 4)?,
        };
        let steal = Q::ONE.sub(fraction)?.mul(Q::int(100))?;
        // Round half up to an integer percentage.
        let pct = steal.add(Q::new(1, 2)?)?.floor_div(Q::ONE)?;
        let mut c2 = ctx.clone();
        c2.voice = Some(v);
        c2.grace = Some(GraceInfo {
            slash: false,
            length: Q::ZERO,
            steal_previous: Some(u32::try_from(pct.clamp(0, 100)).unwrap_or(0)),
            after: true,
        });
        let items: Vec<&'a Item> = a.items.iter().collect();
        self.walk_list(&items, &mut c2, end)?;
        Ok(end)
    }

    // ---- simultaneous music ----------------------------------------------------------------

    fn sim(&mut self, items: &'a [Item], ctx: &mut Ctx, t: Q) -> R<Q> {
        let has_sep = items.iter().any(|i| matches!(i, Item::VoiceSep(_)));
        if has_sep {
            let mut branches: Vec<Vec<&'a Item>> = vec![Vec::new()];
            for it in items {
                if matches!(it, Item::VoiceSep(_)) {
                    branches.push(Vec::new());
                } else {
                    branches.last_mut().expect("nonempty").push(it);
                }
            }
            let mut end = t;
            let main = self.ensure_voice(ctx);
            // `<< .. \\ .. >>` engraves its first voice with \voiceOne (stems up).
            let main_stem = self.vstate[main].stem;
            let main_scripts = self.vstate[main].script_dir;
            // Each branch starts on the staff the voice is on, and a `\change Staff` inside one
            // ends with it.
            let main_staff = self.vstate[main].cur_staff;
            let main_change = self.vstate[main].change_to.clone();
            let main_home = self.tl.voices[main].home;
            // The outer Voice context waits while the first branch engraves in Voice "1".
            let mut outer_context = None;
            for (k, branch) in branches.iter().enumerate() {
                if k == 0 {
                    self.vstate[main].stem = Some(Dir::Up);
                    self.vstate[main].script_dir = Some(Dir::Up);
                    let inner = match self.branch_contexts.remove(&main) {
                        Some((until, c)) if until == t => c,
                        _ => posts::VoiceContext {
                            id: self.new_context(),
                            ..posts::VoiceContext::default()
                        },
                    };
                    outer_context = Some(self.switch_context(main, inner));
                }
                let mut c2 = ctx.clone();
                let mut branch_voice = None;
                if k > 0 {
                    let staff = main_staff;
                    let explicit = branch.iter().find_map(|i| hint_of(i, 0));
                    let v = match self.branch_voices.get(&(main, k)) {
                        Some(&(v, until)) if until == t && self.tl.voices[v].home == main_home => v,
                        _ => self.new_voice_p(
                            staff,
                            None,
                            explicit.unwrap_or(k as u32),
                            None,
                            u8::from(explicit.is_none()),
                        ),
                    };
                    let side = if k % 2 == 1 { Dir::Down } else { Dir::Up };
                    self.vstate[v].stem = Some(side);
                    self.vstate[v].script_dir = Some(side);
                    // A voice split off after `\change Staff` starts on that staff and belongs
                    // to the same hand as the first.
                    self.tl.voices[v].home = main_home;
                    self.vstate[v].cur_staff = staff;
                    self.vstate[v].change_to = main_change.clone();
                    c2.voice = Some(v);
                    branch_voice = Some(v);
                }
                let e = self.walk_list(branch, &mut c2, t)?;
                end = end.max(e);
                if let Some(v) = branch_voice {
                    self.branch_voices.insert((main, k), (v, e));
                }
                if k == 0 {
                    self.vstate[main].stem = main_stem;
                    self.vstate[main].script_dir = main_scripts;
                    self.vstate[main].cur_staff = main_staff;
                    self.vstate[main].change_to = main_change.clone();
                    // LilyPond engraves this branch in Voice "1", a context of its own.
                    if e > t {
                        self.tl.voices[main].branches.push((t, e));
                    }
                    if let Some(outer) = outer_context.take() {
                        let inner = self.switch_context(main, outer);
                        self.branch_contexts.insert(main, (e, inner));
                    }
                }
            }
            return Ok(end);
        }
        // Without \\: contexts run in parallel; plain music branches overlay. The first
        // branch with notes continues the current voice, later ones become new voices, and
        // branches without notes (a \global line) only contribute their attributes and
        // directions to the voice they run beside.
        let mut end = t;
        let mut main_taken = false;
        let in_staff = ctx.staff.is_some() || ctx.voice.is_some();
        let mut deferred: Vec<&'a Item> = Vec::new();
        let mut prev_mark = self.created.len();
        let mut taken = 0;
        for (i, it) in items.iter().enumerate() {
            if taken > 0 {
                taken -= 1;
                continue;
            }
            if matches!(it, Item::Comment(_)) {
                continue;
            }
            // `music \addlyrics {..}`: the lyrics follow the voice of the music before them.
            let added = match it {
                Item::Lyrics(l) if l.keyword == Some(LyricsKeyword::Addlyrics) => {
                    let mut syl = Vec::new();
                    collect_syllables_items(&l.items, &mut syl)?;
                    Some(syl)
                }
                Item::Addlyrics(a) => {
                    let mut syl = Vec::new();
                    self.collect_syllables(&a.music, &mut syl, 0)?;
                    Some(syl)
                }
                _ => None,
            };
            if let Some(syl) = added {
                if let Some(v) = self.created.get(prev_mark).copied() {
                    self.lyric_lines.push(LyricLine {
                        target: LyricTarget::Voice(v),
                        syllables: syl,
                        prefer: None,
                        graces: false,
                    });
                }
                continue;
            }
            prev_mark = self.created.len();
            if self.is_context(it) || !in_staff && !self.has_sounding(it, 0)? {
                let mut c2 = ctx.clone();
                let (tail, used) = context_tail(it, items[i + 1..].iter());
                self.context_tail = tail;
                taken = used;
                let e = self.walk(it, &mut c2, t);
                self.context_tail.clear();
                let e = e?;
                end = end.max(e);
                if !self.is_context(it) {
                    self.adopt(ctx, &c2);
                }
                continue;
            }
            if !self.has_sounding(it, 0)? {
                deferred.push(it);
                continue;
            }
            let mut c2 = ctx.clone();
            if main_taken {
                let staff = match ctx.voice {
                    Some(v) => self.vstate[v].cur_staff,
                    None => self.ensure_staff(ctx),
                };
                let k = self.tl.voices.iter().filter(|v| v.home == staff).count() as u32;
                let explicit = hint_of(it, 0);
                let v = self.new_voice_p(
                    staff,
                    None,
                    explicit.unwrap_or(k.min(3)),
                    None,
                    u8::from(explicit.is_none()),
                );
                if let Some(main) = ctx.voice {
                    self.vstate[v].change_to = self.vstate[main].change_to.clone();
                }
                c2.voice = Some(v);
                c2.staff = Some(staff);
            } else {
                if in_staff {
                    let v = self.ensure_voice(ctx);
                    c2.voice = Some(v);
                }
                main_taken = true;
            }
            let e = self.walk(it, &mut c2, t)?;
            end = end.max(e);
            if !main_taken || c2.voice.is_some() && ctx.voice.is_none() {
                self.adopt(ctx, &c2);
            }
        }
        for it in deferred {
            // Attributes go to the staff; directions to a voice merged into the main one.
            let main = if ctx.voice.is_some() || in_staff {
                Some(self.ensure_voice(ctx))
            } else {
                None
            };
            let mut c2 = ctx.clone();
            let mut merged = None;
            if let Some(m) = main {
                let staff = self.vstate[m].cur_staff;
                let v = self.new_voice(staff, None, 0, Some(m));
                c2.voice = Some(v);
                c2.staff = Some(staff);
                // LilyPond's voice is the same: a hairpin open in one ends in the other.
                self.vstate[v].posts.hairpin = self.vstate[m].posts.hairpin.take();
                self.vstate[v].posts.engraved.id = self.vstate[m].posts.engraved.id;
                merged = Some((m, v));
            }
            let e = self.walk(it, &mut c2, t)?;
            if let Some((m, v)) = merged {
                if let Some(open) = self.vstate[v].posts.hairpin.take() {
                    self.vstate[m].posts.hairpin = Some(open);
                }
            }
            end = end.max(e);
        }
        Ok(end)
    }

    /// Makes `to` the Voice context voice `v` engraves in and returns the one it left, whose
    /// slurs with a spanner id keep their numbers while it waits.
    fn switch_context(&mut self, v: VoiceId, to: posts::VoiceContext) -> posts::VoiceContext {
        let st = &mut self.vstate[v].posts;
        let left = std::mem::replace(&mut st.engraved, to);
        let numbers =
            |c: &posts::VoiceContext| c.ids.iter().map(|(_, _, n)| *n).collect::<Vec<_>>();
        let back = numbers(&st.engraved);
        st.parked.retain(|n| !back.contains(n));
        st.parked.extend(numbers(&left));
        left
    }

    fn is_context(&self, it: &Item) -> bool {
        matches!(it, Item::Context(_) | Item::Lyricsto(_) | Item::Lyrics(_))
    }

    /// Does the music contain anything printed in a voice (notes, chords, rests)?
    fn has_sounding(&self, item: &Item, depth: usize) -> R<bool> {
        if depth > MAX_DEPTH {
            return Err(ExportError::limit("music is nested too deeply"));
        }
        Ok(match item {
            Item::Note(_) | Item::Chord(_) | Item::Rest(_) | Item::Mrest(_) => true,
            Item::Verbatim(v) => {
                v.kind == "other" && parse_note_text(&v.lily, self.names).is_some()
            }
            Item::Tuplet(t) => self.any_sounding(&t.items, depth)?,
            Item::Grace(g) => self.any_sounding(&g.items, depth)?,
            Item::AfterGrace(a) => self.has_sounding(&a.main, depth + 1)?,
            Item::Seq(g) | Item::Sim(g) => self.any_sounding(&g.items, depth)?,
            Item::Repeat(r) => {
                self.has_sounding(&r.music, depth + 1)?
                    || match &r.alternatives {
                        Some(a) => self.any_sounding(a, depth)?,
                        None => false,
                    }
            }
            Item::BarRef(b) => match self.bars.get(&(b.stream.as_str(), b.label.as_str())) {
                Some(Bar::Structured(sb)) => self.any_sounding(&sb.items, depth)?,
                Some(Bar::TextOnly(_)) => {
                    match self.text_music.get(&(b.stream.as_str(), b.label.as_str())) {
                        Some(items) => self.any_sounding(items, depth)?,
                        None => true,
                    }
                }
                None => match self.vars.get(format!("{}.{}", b.stream, b.label).as_str()) {
                    Some(v) => self.has_sounding(v, depth + 1)?,
                    None => false,
                },
            },
            Item::Ref(r) => match self.vars.get(r.name.as_str()) {
                Some(v) => self.has_sounding(v, depth + 1)?,
                None => false,
            },
            Item::Context(c) => self.has_sounding(&c.music, depth + 1)?,
            Item::Mode(m) => self.has_sounding(&m.music, depth + 1)?,
            _ => false,
        })
    }

    fn any_sounding(&self, items: &[Item], depth: usize) -> R<bool> {
        for it in items {
            if self.has_sounding(it, depth + 1)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    // ---- contexts ------------------------------------------------------------------------------

    fn find_staff(&self, name: &str) -> Option<StaffId> {
        self.tl
            .staves
            .iter()
            .rposition(|s| s.name.as_deref() == Some(name))
    }

    fn find_voice(&self, name: &str) -> Option<VoiceId> {
        self.tl
            .voices
            .iter()
            .rposition(|v| v.name.as_deref() == Some(name))
    }

    /// The context's music, followed by the function arguments the model keeps after it.
    fn context_music(&mut self, music: &'a Item, tail: &[&'a Item], ctx: &mut Ctx, t: Q) -> R<Q> {
        if tail.is_empty() {
            return self.walk(music, ctx, t);
        }
        if matches!(music, Item::Context(_)) {
            self.context_tail = tail.to_vec();
            let r = self.walk(music, ctx, t);
            self.context_tail.clear();
            return r;
        }
        let mut items = Vec::with_capacity(tail.len() + 1);
        items.push(music);
        items.extend_from_slice(tail);
        self.walk_list(&items, ctx, t)
    }

    fn context(&mut self, c: &'a Context, ctx: &mut Ctx, t: Q) -> R<Q> {
        let tail = std::mem::take(&mut self.context_tail);
        let with = c.with.as_deref().unwrap_or(&[]);
        match c.context.as_str() {
            "Staff"
            | "DrumStaff"
            | "RhythmicStaff"
            | "TabStaff"
            | "VaticanaStaff"
            | "MensuralStaff"
            | "PetrucciStaff"
            | "KievanStaff"
            | "GregorianTranscriptionStaff" => {
                let drum = c.context == "DrumStaff";
                let existing = match (&c.keyword, &c.name) {
                    (ContextKeyword::Context, Some(n)) => self.find_staff(n),
                    _ => None,
                };
                let staff = match existing {
                    Some(s) => s,
                    None => {
                        let part = match ctx.multi {
                            Some(p) => p,
                            None => self.new_part(),
                        };
                        let s = self.new_staff(part, c.name.clone(), drum);
                        // In a PianoStaff the group's own settings come first.
                        self.apply_with(part, with);
                        s
                    }
                };
                if c.context == "RhythmicStaff" {
                    self.tl.staves[staff].lines = Some(1);
                    self.tl.staves[staff].clef_hidden = true;
                }
                for it in with {
                    if let BlockItem::Verbatim(v) = it {
                        if let Some(n) = line_count(&v.lily) {
                            self.tl.staves[staff].lines = Some(n);
                        }
                    }
                }
                let part = self.tl.staves[staff].part;
                let mut c2 = ctx.clone();
                c2.part = Some(part);
                c2.staff = Some(staff);
                c2.voice = None;
                c2.drum = ctx.drum || drum;
                self.last_staff = Some(staff);
                self.context_music(&c.music, &tail, &mut c2, t)
            }
            "PianoStaff" | "GrandStaff" => {
                let part = self.new_part();
                self.apply_with(part, with);
                for it in with {
                    if let BlockItem::Assign(a) = it {
                        if a.name == "connectArpeggios" {
                            let on = a.value.trim() == "##t";
                            self.connect_arpeggios
                                .entry(part)
                                .or_default()
                                .push((t, on));
                        }
                    }
                }
                let mut c2 = ctx.clone();
                c2.multi = Some(part);
                c2.part = Some(part);
                c2.staff = None;
                c2.voice = None;
                self.context_music(&c.music, &tail, &mut c2, t)
            }
            "StaffGroup" | "ChoirStaff" | "InnerStaffGroup" | "InnerChoirStaff" => {
                let first = self.tl.parts.len();
                let mut c2 = ctx.clone();
                c2.part = None;
                c2.staff = None;
                c2.voice = None;
                c2.multi = None;
                let end = self.context_music(&c.music, &tail, &mut c2, t)?;
                let last = self.tl.parts.len();
                if last > first {
                    let mut name = None;
                    let mut abbr = None;
                    let mut vocal = (None, None);
                    for it in with {
                        if let BlockItem::Assign(a) = it {
                            let v = text::header_value(&a.value).map(|r| {
                                r.iter()
                                    .map(|x| x.text.as_str())
                                    .collect::<Vec<_>>()
                                    .join(" ")
                            });
                            match a.name.as_str() {
                                "instrumentName" => name = v,
                                "shortInstrumentName" => abbr = v,
                                "vocalName" => vocal.0 = v,
                                "shortVocalName" => vocal.1 = v,
                                _ => {}
                            }
                        }
                    }
                    let name = name.or(vocal.0);
                    let abbr = abbr.or(vocal.1);
                    self.tl.groups.push(Group {
                        first,
                        end: last,
                        symbol: "bracket",
                        // LilyPond's choir staves have no span bars: bar lines per staff.
                        barline: !c.context.ends_with("ChoirStaff"),
                        name,
                        abbr,
                    });
                }
                Ok(end)
            }
            "Voice" | "CueVoice" | "DrumVoice" | "TabVoice" | "NullVoice" => {
                let existing = match (&c.keyword, &c.name) {
                    (ContextKeyword::Context, Some(n)) => self.find_voice(n),
                    _ => None,
                };
                let v = match existing {
                    Some(v) => v,
                    None => {
                        let staff = match ctx.voice {
                            Some(v) => self.vstate[v].cur_staff,
                            None => self.ensure_staff(ctx),
                        };
                        let hint = hint_of(&c.music, 0).unwrap_or(0);
                        let v = self.new_voice(staff, c.name.clone(), hint, None);
                        if let Some(parent) = ctx.voice {
                            self.vstate[v].change_to = self.vstate[parent].change_to.clone();
                        }
                        v
                    }
                };
                let mut c2 = ctx.clone();
                c2.voice = Some(v);
                c2.drum = ctx.drum || c.context == "DrumVoice";
                if c.context == "NullVoice" {
                    // A NullVoice only carries lyrics alignment; its notes are not printed.
                    self.tl.voices[v].merge_into = None;
                    self.tl.voices[v].null = true;
                }
                self.context_music(&c.music, &tail, &mut c2, t)
            }
            "Lyrics" => {
                let mut c2 = ctx.clone();
                c2.voice = None;
                // `\new Lyrics = "l1" \context Lyrics = "l1" \lyricsto ..` (the music of a new
                // Lyrics context names it again): one line with the settings of both.
                let mut music: &'a Item = &c.music;
                let mut withs = vec![with];
                let mut name = c.name.as_ref();
                while let Item::Context(inner) = music {
                    if inner.context != "Lyrics" || withs.len() > 64 {
                        break;
                    }
                    withs.push(inner.with.as_deref().unwrap_or(&[]));
                    name = inner.name.as_ref().or(name);
                    music = &inner.music;
                }
                if matches!(music, Item::Context(_)) {
                    // `\new Lyrics = "s" \new Staff ..` (an empty line of a choir template):
                    // LilyPond creates the staff in the enclosing context. The line, filled
                    // later by `\context Lyrics = "s" \lyricsto`, prints above that staff.
                    let first = self.tl.voices.len();
                    let end = self.context_music(music, &tail, ctx, t)?;
                    if let Some(n) = name {
                        if self.lyric_hosts.len() < 1024 {
                            let voices = self.tl.voices[first..]
                                .iter()
                                .filter_map(|v| v.name.clone())
                                .collect();
                            self.lyric_hosts.insert(n.clone(), voices);
                        }
                    }
                    return Ok(end);
                }
                let mut assoc = None;
                let mut above = false;
                let mut graces = false;
                // `\with { stanza = "1." ignoreMelismata = ##t }`: the line starts with them.
                let mut init = Vec::new();
                for it in withs.into_iter().flatten() {
                    if let BlockItem::Verbatim(v) = it {
                        if v.lily.contains("LyricText") {
                            crate::lyrics::push_setting(&v.lily, &mut init)?;
                        }
                    }
                    if let BlockItem::Assign(a) = it {
                        if a.name == "associatedVoice" {
                            assoc = Some(text::unquote(&a.value));
                        }
                        if a.name == "includeGraceNotes" {
                            graces = a.value.trim() == "##t";
                        }
                        if matches!(a.name.as_str(), "stanza" | "ignoreMelismata") {
                            crate::lyrics::push_setting(
                                &format!("\\set {} = {}", a.name, a.value),
                                &mut init,
                            )?;
                        }
                        // Lyrics aligned above a staff are printed above it.
                        if a.name == "alignAboveContext" {
                            above = true;
                        }
                    }
                }
                if let (Item::Lyricsto(l), Some(n)) = (music, name) {
                    above |= self
                        .lyric_hosts
                        .get(n)
                        .is_some_and(|voices| voices.contains(&l.voice));
                }
                if above {
                    self.lyric_above.push(self.lyric_lines.len());
                }
                let mut syl = init;
                match (music, assoc) {
                    (Item::Lyricsto(_), assoc) => {
                        let first = self.lyric_lines.len();
                        let end = self.walk(music, &mut c2, t)?;
                        if let Some(line) = self.lyric_lines.get_mut(first) {
                            syl.append(&mut line.syllables);
                            line.syllables = syl;
                            line.prefer = assoc;
                            line.graces = graces;
                        }
                        Ok(end)
                    }
                    (_, Some(name)) => {
                        self.collect_syllables(music, &mut syl, 0)?;
                        self.lyric_lines.push(LyricLine {
                            target: LyricTarget::Named(name),
                            syllables: syl,
                            prefer: None,
                            graces: false,
                        });
                        Ok(t)
                    }
                    _ => {
                        self.collect_syllables(music, &mut syl, 0)?;
                        self.lyric_lines.push(LyricLine {
                            target: LyricTarget::Timed {
                                staff: self.last_staff,
                                start: t,
                            },
                            syllables: syl,
                            prefer: None,
                            graces: false,
                        });
                        Ok(t)
                    }
                }
            }
            "Dynamics" => {
                let Some(staff) = self.last_staff else {
                    return Ok(t);
                };
                let target = self.tl.staves[staff]
                    .implicit_voice
                    .or_else(|| self.tl.voices.iter().position(|v| v.home == staff));
                let v = self.new_voice(staff, None, 0, target);
                let mut c2 = ctx.clone();
                c2.part = Some(self.tl.staves[staff].part);
                c2.staff = Some(staff);
                c2.voice = Some(v);
                self.context_music(&c.music, &tail, &mut c2, t)
            }
            "Score" => {
                let mut c2 = ctx.clone();
                self.context_music(&c.music, &tail, &mut c2, t)
            }
            "ChordNames" | "FiguredBass" => self.symbol_context(c, ctx, t),
            "Devnull" | "NoteNames" | "FretBoards" => Ok(t),
            _ => {
                let mut c2 = ctx.clone();
                self.context_music(&c.music, &tail, &mut c2, t)
            }
        }
    }

    // ---- repeats -------------------------------------------------------------------------------

    fn repeat(&mut self, r: &'a Repeat, ctx: &mut Ctx, t: Q) -> R<Q> {
        let count = r.count.unwrap_or(2).clamp(1, 10_000) as u32;
        match r.kind.as_str() {
            "volta" | "segno" if !ctx.unfold => {
                let segno = (r.kind == "segno").then_some(t);
                self.volta(r, count, segno, ctx, t)
            }
            "tremolo" => self.tremolo(r, count, ctx, t),
            _ => {
                // unfold, percent and unfolded voltas: the music written out `count` times,
                // pass p taking the alternative LilyPond plays on that pass.
                let (body, alts) = split_repeat(r);
                let k = alts.len() as u32;
                let mut cur = t;
                for pass in 1..=count {
                    let mut list: Vec<&'a Item> = Vec::new();
                    for b in &body {
                        match b {
                            BodyItem::Plain(it) | BodyItem::Unfolded(it) => list.push(it),
                            BodyItem::Volta(nums, it) => {
                                if nums.contains(&pass) {
                                    list.push(it);
                                }
                            }
                        }
                    }
                    let outer = ctx.repeat.replace(RepeatPass::Unfold { pass, count });
                    let walked = self.walk_list(&list, ctx, cur);
                    ctx.repeat = outer;
                    let from = cur;
                    cur = walked?;
                    if pass == 1 && r.kind == "percent" && !ctx.unfold && count > 1 {
                        self.percent(ctx, from, cur, count);
                    }
                    if k > 0 {
                        let idx = pass_alternative(&alts, pass, count);
                        cur = self.unfolded_alt(&alts[idx], pass, ctx, cur)?;
                    }
                }
                Ok(cur)
            }
        }
    }

    /// An alternative on pass `pass` of an unfolded repeat.
    fn unfolded_alt(&mut self, alt: &Alt<'a>, pass: u32, ctx: &mut Ctx, t: Q) -> R<Q> {
        if alt.plays.as_ref().is_some_and(|p| !p.contains(&pass)) {
            return Ok(t);
        }
        self.walk(alt.music, ctx, t)
    }

    /// Records the first pass `[from, to)` of a `\repeat percent` for its repeat signs.
    fn percent(&mut self, ctx: &mut Ctx, from: Q, to: Q, count: u32) {
        if to <= from {
            return;
        }
        // Signs need a staff; a repeat around whole staves gets none.
        let Some(staff) = ctx.voice.map(|v| self.vstate[v].cur_staff).or(ctx.staff) else {
            return;
        };
        // One note value throughout gives the slashes of a beat repeat.
        let mut value: Option<Option<u32>> = None;
        if let Some(v) = ctx.voice {
            for e in &self.tl.voices[v].events {
                if e.onset < from || e.onset >= to || e.grace.is_some() {
                    continue;
                }
                let this = match (&e.written, e.tuplets.is_empty()) {
                    (Some(w), true) if w.dots == 0 => Some(w.ty.beams()),
                    _ => None,
                };
                value = match value {
                    None => Some(this),
                    Some(prev) if prev == this => Some(prev),
                    Some(_) => Some(None),
                };
            }
        }
        if !self
            .tl
            .percents
            .iter()
            .any(|p| p.staff == staff && p.start == from)
        {
            self.tl.percents.push(Percent {
                staff,
                start: from,
                len: to.sub(from).unwrap_or(Q::ZERO),
                count,
                beams: value.flatten(),
            });
        }
    }

    /// A repeat event: printed for a volta repeat, kept for playback for a segno repeat.
    fn repeat_ev(&mut self, segno: bool, t: Q, ev: RepeatEv) {
        let seq = self.next_seq();
        if segno {
            self.tl.segno_repeats.push((t, seq, ev));
        } else {
            self.tl.repeats.push((t, seq, ev));
        }
    }

    /// A printed repeat: `\repeat volta`, or `\repeat segno` (`segno`: its start), which
    /// differs only in notation.
    fn volta(&mut self, r: &'a Repeat, count: u32, segno: Option<Q>, ctx: &mut Ctx, t: Q) -> R<Q> {
        self.repeat_ev(segno.is_some(), t, RepeatEv::Forward);
        let (body, alternatives) = split_repeat(r);
        let outer = ctx.repeat.replace(RepeatPass::Volta { count, segno });
        let nested = self.nested_alternatives;
        let walked = self.repeat_body(&body, ctx, t);
        ctx.repeat = outer;
        let body_end = walked?;
        // A nested `\alternative` wrote the endings and the repeat sign.
        if alternatives.is_empty() && self.nested_alternatives > nested {
            return Ok(body_end);
        }
        self.endings(alternatives, count, segno, ctx, body_end)
    }

    /// The body of a printed repeat; `\volta n` music in it is printed and remembered as
    /// played on its passes only.
    fn repeat_body(&mut self, body: &[BodyItem<'a>], ctx: &mut Ctx, t: Q) -> R<Q> {
        let mut cur = t;
        let mut plain: Vec<&'a Item> = Vec::new();
        for b in body {
            match b {
                BodyItem::Plain(it) => plain.push(it),
                BodyItem::Unfolded(it) => {
                    cur = self.walk_list(&plain, ctx, cur)?;
                    plain.clear();
                    cur = self.unfolded_music(it, ctx, cur)?;
                }
                BodyItem::Volta(nums, it) => {
                    cur = self.walk_list(&plain, ctx, cur)?;
                    plain.clear();
                    let from = cur;
                    cur = self.walk(it, ctx, cur)?;
                    self.tl.volta_music.push((from, cur, nums.clone()));
                }
            }
        }
        self.walk_list(&plain, ctx, cur)
    }

    /// The endings of a printed repeat, from the end of its body. A segno repeat whose
    /// alternatives are played in order marks them with coda signs instead of brackets.
    fn endings(
        &mut self,
        alternatives: Alternatives<'a>,
        count: u32,
        segno: Option<Q>,
        ctx: &mut Ctx,
        body_end: Q,
    ) -> R<Q> {
        let times = (count > 2).then_some(count);
        let hidden = segno.is_some();
        if alternatives.is_empty() {
            self.repeat_ev(hidden, body_end, RepeatEv::Backward(times));
            if let Some(start) = segno {
                let returns = count.saturating_sub(1) as usize;
                self.segno_marks(ctx, start, &[(body_end, returns)], false)?;
            }
            return Ok(body_end);
        }
        let k = alternatives.len() as u32;
        let surplus = count.saturating_sub(k);
        let mut next_number = 1;
        let mut numbered: Vec<Vec<u32>> = Vec::new();
        for (j, alt) in alternatives.iter().enumerate() {
            let nums: Vec<u32> = match &alt.numbers {
                Some(n) if !n.is_empty() => n.clone(),
                _ => {
                    let width = if j == 0 { surplus + 1 } else { 1 };
                    (next_number..next_number + width).collect()
                }
            };
            next_number = nums.iter().copied().max().unwrap_or(next_number) + 1;
            numbered.push(nums);
        }
        // Coda signs only for alternatives performed in order (LilyPond: else brackets).
        let in_order = numbered.windows(2).all(|w| {
            let (a, b) = (&w[0], &w[1]);
            a.iter().max() < b.iter().min()
        }) && numbered.iter().all(|n| n.windows(2).all(|w| w[0] < w[1]));
        let brackets = !hidden || !in_order;
        let mut cur = body_end;
        let last = alternatives.len() - 1;
        let mut ranges: Vec<(Q, Q, Vec<u32>)> = Vec::new();
        for (j, (alt, nums)) in alternatives.into_iter().zip(numbered).enumerate() {
            let label = nums
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            let start_ev = RepeatEv::EndingStart(label.clone());
            if brackets && hidden {
                self.repeat_ev(false, cur, start_ev.clone());
            }
            self.repeat_ev(hidden, cur, start_ev);
            let end = self.walk(alt.music, ctx, cur)?;
            if let Some(plays) = alt.plays {
                self.tl.volta_music.push((cur, end, plays));
            }
            let stop_ev = if j < last {
                RepeatEv::EndingStop(label)
            } else {
                RepeatEv::EndingDiscontinue(label)
            };
            // The last alternative returns too when one of its passes is not the last
            // (`\volta 1,3` before `\volta 2` of three passes): LilyPond prints its repeat
            // sign. Recorded before its stop, which closes the repeat for the MIDI's unfolding
            // (it plays the passes by the endings' numbers either way).
            if j == last && !hidden && nums.iter().any(|n| *n < count) {
                self.repeat_ev(hidden, end, RepeatEv::Backward(times));
            }
            if brackets && hidden {
                self.repeat_ev(false, end, stop_ev.clone());
            }
            self.repeat_ev(hidden, end, stop_ev);
            if j < last {
                self.repeat_ev(hidden, end, RepeatEv::Backward(times));
            }
            ranges.push((cur, end, nums));
            cur = end;
        }
        if let Some(start) = segno {
            if in_order {
                self.coda_marks(ctx, start, &ranges)?;
            }
            // Each alternative before the last returns once per pass it is played on.
            let returns: Vec<(Q, usize)> =
                ranges[..last].iter().map(|r| (r.1, r.2.len())).collect();
            self.segno_marks(ctx, start, &returns, true)?;
        }
        Ok(cur)
    }

    /// Name of the marks of the segno repeat starting at `start` (1-based).
    fn segno_number(&mut self, start: Q) -> usize {
        match self.segnos.iter().position(|s| *s == start) {
            Some(i) => i + 1,
            None => {
                self.segnos.push(start);
                self.segnos.len()
            }
        }
    }

    /// A form direction; returns its `seq`.
    fn form_dir(
        &mut self,
        ctx: &mut Ctx,
        at: Q,
        sign: Option<FormSign>,
        words: Option<String>,
        sound: Vec<(&'static str, String)>,
        end: bool,
    ) -> usize {
        let words = words
            .map(|text| {
                vec![TextRun {
                    text,
                    italic: false,
                    bold: false,
                }]
            })
            .unwrap_or_default();
        self.timed_dir(
            ctx,
            at,
            DirEv {
                kind: DirKind::Form {
                    sign,
                    words,
                    sound,
                    end,
                },
                placement: Some("above"),
                src: None,
                tag: None,
            },
        );
        self.seq
    }

    /// The segno at the start of a segno repeat and the return instruction at the end of
    /// the body or of each alternative but the last: `(end, times it returns)`. Their words
    /// and sounds are settled in `finish_segnos`.
    fn segno_marks(
        &mut self,
        ctx: &mut Ctx,
        start: Q,
        returns: &[(Q, usize)],
        alternatives: bool,
    ) -> R<()> {
        let n = self.segno_number(start);
        let name = format!("segno{n}");
        let segno = self.form_dir(
            ctx,
            start,
            Some(FormSign::Segno),
            None,
            vec![("segno", name.clone())],
            false,
        );
        let mut form = SegnoForm {
            start,
            name,
            segno,
            returns: Vec::new(),
        };
        for &(end, times) in returns {
            if times == 0 {
                continue;
            }
            let seq = self.form_dir(ctx, end, None, None, Vec::new(), true);
            form.returns.push((seq, end, times, alternatives));
        }
        self.segno_forms.push(form);
        Ok(())
    }

    /// Puts the direction `seq` below the staff.
    fn place_below(&mut self, seq: usize) {
        let dirs = self.tl.parts.iter_mut().flat_map(|p| p.dirs.iter_mut());
        if let Some(d) = dirs.filter(|d| d.seq == seq).map(|d| &mut d.dir).next() {
            d.placement = Some("below");
        } else if let Some((_, d, _)) = self.orphan_dirs.iter_mut().find(|o| o.2 == seq) {
            d.placement = Some("below");
        }
    }

    /// Counts the `\segnoMark` and `\codaMark` signs in time order, as LilyPond's counters do:
    /// a number is itself, `\default` one more than the sign before; signs of one kind at one
    /// moment (in several staves) are one sign. The count is how many signs stand side by side.
    fn finish_signs(&mut self) {
        let mut signs = std::mem::take(&mut self.signs);
        signs.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
        let mut counts: HashMap<usize, u8> = HashMap::new();
        for sign in [FormSign::Segno, FormSign::Coda] {
            let mut last = 0u32;
            let mut at: Option<(Q, u32)> = None;
            for &(seq, t, _, number) in signs.iter().filter(|x| x.2 == sign) {
                let n = match at {
                    Some((when, n)) if when == t => n,
                    _ => number.unwrap_or(last + 1),
                };
                at = Some((t, n));
                last = n;
                counts.insert(seq, n.clamp(1, u32::from(u8::MAX)) as u8);
            }
        }
        for part in &mut self.tl.parts {
            for d in &mut part.dirs {
                if let DirKind::Signs { count, .. } = &mut d.dir.kind {
                    if let Some(&n) = counts.get(&d.seq) {
                        *count = n;
                    }
                }
            }
        }
    }

    /// Settles the marks of the segno repeats once every staff is walked. A repeat from the
    /// start is a da capo (no segno) unless a `\segnoMark` stands there, in any staff, as
    /// the mark is the score's. A written `\segnoMark` or `\codaMark` at the moment of
    /// the repeat's own sign is printed once.
    fn finish_segnos(&mut self) {
        let forms = std::mem::take(&mut self.segno_forms);
        let segno_at_start = self.tl.parts.iter().any(|p| {
            p.dirs.iter().any(|d| {
                let Anchor::Time { at, .. } = d.anchor;
                at.is_zero()
                    && matches!(
                        d.dir.kind,
                        DirKind::Segno
                            | DirKind::Signs {
                                sign: FormSign::Segno,
                                ..
                            }
                    )
            })
        });
        // The return instructions by seq: their words and `<sound>` attributes.
        type Return = (String, Vec<(&'static str, String)>);
        let mut words: HashMap<usize, Return> = HashMap::new();
        let mut dropped: Vec<usize> = Vec::new();
        for form in &forms {
            let da_capo = form.start.is_zero() && !segno_at_start;
            if da_capo {
                dropped.push(form.segno);
            }
            for &(seq, end, times, alternatives) in &form.returns {
                let mut text = String::from(if da_capo { "D.C." } else { "D.S." });
                if times > 1 {
                    text.push_str(&format!(" {times} V."));
                }
                if alternatives {
                    text.push_str(" al Coda");
                } else if self.fines.iter().any(|f| *f <= end) {
                    text.push_str(" al Fine");
                }
                let mut sound = if da_capo {
                    vec![("dacapo", "yes".to_string())]
                } else {
                    vec![("dalsegno", form.name.clone())]
                };
                if times > 1 {
                    let list: Vec<String> = (1..=times).map(|i| i.to_string()).collect();
                    sound.push(("time-only", list.join(", ")));
                }
                words.insert(seq, (text, sound));
            }
        }
        for part in &mut self.tl.parts {
            part.dirs.retain(|d| !dropped.contains(&d.seq));
            // A written sign at the moment of the repeat's own one gives way to it, which
            // carries the sound.
            let mut written: Vec<usize> = Vec::new();
            for d in &part.dirs {
                let DirKind::Form {
                    sign: Some(sign), ..
                } = &d.dir.kind
                else {
                    continue;
                };
                let kind = match sign {
                    FormSign::Segno => DirKind::Segno,
                    FormSign::Coda => DirKind::Coda,
                };
                let Anchor::Time { at, .. } = d.anchor;
                if let Some(w) = part.dirs.iter().find(|w| {
                    let Anchor::Time { at: t, .. } = w.anchor;
                    let same = w.dir.kind == kind
                        || matches!(&w.dir.kind, DirKind::Signs { sign: s, .. } if s == sign);
                    t == at && same && !written.contains(&w.seq)
                }) {
                    written.push(w.seq);
                }
            }
            part.dirs.retain(|d| !written.contains(&d.seq));
            for d in &mut part.dirs {
                let DirKind::Form {
                    words: runs, sound, ..
                } = &mut d.dir.kind
                else {
                    continue;
                };
                if let Some((text, s)) = words.get(&d.seq) {
                    *runs = vec![TextRun {
                        text: text.clone(),
                        italic: false,
                        bold: false,
                    }];
                    *sound = s.clone();
                }
            }
        }
    }

    /// Coda signs at the alternatives of a segno repeat (`(start, end, passes)`): each one
    /// marks where the last pass jumps to the next; a final alternative without music gets
    /// no sign (a section label goes there), only the jump target.
    fn coda_marks(&mut self, ctx: &mut Ctx, start: Q, alts: &[(Q, Q, Vec<u32>)]) -> R<()> {
        let n = self.segno_number(start);
        let k = alts.len();
        let name = |j: usize| {
            if k == 2 {
                format!("coda{n}")
            } else {
                format!("coda{n}-{j}")
            }
        };
        let total = alts
            .iter()
            .flat_map(|a| a.2.iter().copied())
            .max()
            .unwrap_or(2);
        for (j, (from, to, passes)) in alts.iter().enumerate() {
            let mut sound = Vec::new();
            if j > 0 {
                sound.push(("coda", name(j)));
            }
            if j + 1 < k {
                sound.push(("tocoda", name(j + 1)));
                // An alternative is reached from its first pass on (a later one through the
                // jumps before it) and jumps on every pass after its own; MusicXML counts
                // the times the point is reached, by default jumping the second time.
                let first = passes.iter().min().copied().unwrap_or(1);
                let last = passes.iter().max().copied().unwrap_or(first);
                let times: Vec<String> = (last + 1..=total)
                    .map(|p| (p + 1 - first).to_string())
                    .collect();
                if times != ["2"] && !times.is_empty() {
                    sound.push(("time-only", times.join(", ")));
                }
            }
            let sign = (j + 1 < k || from != to).then_some(FormSign::Coda);
            self.form_dir(ctx, *from, sign, None, sound, false);
        }
        Ok(())
    }

    fn tremolo(&mut self, r: &'a Repeat, count: u32, ctx: &mut Ctx, t: Q) -> R<Q> {
        let mut notes: Vec<&'a Item> = Vec::new();
        flatten_events(&r.music, &mut notes, 0);
        if notes.len() == 1 {
            // A single-note tremolo: one note lasting the whole repeat, with strokes.
            let d = item_dur(notes[0])
                .ok_or_else(|| ExportError::unsupported("tremolo without notes"))?;
            let len = dur_len(d)?;
            self.extra_lengths.push(len);
            let total = len.mul(Q::int(i64::from(count)))?;
            let beams = written_of(d).ty.beams().max(1);
            let v = self.ensure_voice(ctx);
            let before = self.tl.voices[v].events.len();
            let mut c2 = ctx.clone();
            c2.voice = Some(v);
            self.walk(notes[0], &mut c2, t)?;
            let sounding = total.mul(ctx.scale)?;
            if let Some(ev) = self.tl.voices[v].events.get_mut(before) {
                ev.dur = sounding;
                ev.written = written_for(total);
                ev.marks.push(Mark::Tremolo(TremoloKind::Single, beams));
                ev.tremolo_beams = Some(beams);
                ev.auto_beam = false;
            }
            return t.add(sounding);
        }
        if notes.len() != 2 {
            // Not a two-note tremolo: play the body `count` times.
            let mut cur = t;
            for _ in 0..count {
                cur = self.walk(&r.music, ctx, cur)?;
            }
            return Ok(cur);
        }
        let mut total = Q::ZERO;
        for n in &notes {
            let d = item_dur(n).ok_or_else(|| ExportError::unsupported("tremolo without notes"))?;
            let len = dur_len(d)?;
            self.extra_lengths.push(len);
            total = total.add(len)?;
        }
        let total = total.mul(Q::int(i64::from(count)))?;
        let written = written_for(total);
        let beams = notes
            .first()
            .and_then(|n| item_dur(n))
            .map(|d| written_of(d).ty.beams())
            .unwrap_or(0);
        let v = self.ensure_voice(ctx);
        let mut cur = t;
        for (k, n) in notes.iter().enumerate() {
            let before = self.tl.voices[v].events.len();
            let mut c2 = ctx.clone();
            c2.voice = Some(v);
            self.walk(n, &mut c2, cur)?;
            let half = total.div(Q::int(2))?.mul(ctx.scale)?;
            if let Some(ev) = self.tl.voices[v].events.get_mut(before) {
                ev.dur = half;
                ev.written = written;
                ev.tuplets.push(TupletRef {
                    id: 0,
                    actual: 2,
                    normal: 1,
                });
                ev.marks.push(Mark::Tremolo(
                    if k == 0 {
                        TremoloKind::Start
                    } else {
                        TremoloKind::Stop
                    },
                    beams,
                ));
                ev.tremolo_beams = Some(beams);
                ev.auto_beam = false;
            }
            cur = cur.add(half)?;
        }
        Ok(cur)
    }

    /// A hairpin left open to the end of the music: the playback lets it end after the voice's
    /// last event. The engraving pairs the logged dynamics, hairpins and text spans of each
    /// Voice context as LilyPond does (`dynamics::engrave`).
    fn close_open_hairpins(&mut self) {
        for v in 0..self.vstate.len() {
            if !self.vstate[v].delayed_dirs.is_empty() {
                self.flush_delayed_dirs(v, None);
            }
        }
        if self.engrave {
            let logs: Vec<&[posts::DynEntry]> = self
                .vstate
                .iter()
                .map(|vs| vs.posts.dyn_log.as_slice())
                .collect();
            crate::dynamics::engrave(&mut self.tl, &logs);
            return;
        }
        for (v, vs) in self.vstate.iter_mut().enumerate() {
            let Some(kind) = posts::stop_kind(vs.posts.hairpin.take()) else {
                continue;
            };
            if let Some(ev) = self.tl.voices[v].events.last_mut() {
                ev.dirs_after.push(DirEv {
                    kind,
                    placement: None,
                    src: None,
                    tag: None,
                });
            }
        }
    }

    fn resolve_staff_changes(&mut self) {
        for (from, name, t, seq, clef) in std::mem::take(&mut self.pending_clefs) {
            let part = self.tl.staves[from].part;
            let s = self.tl.parts[part]
                .staves
                .iter()
                .copied()
                .find(|s| self.tl.staves[*s].name.as_deref() == Some(name.as_str()))
                .unwrap_or(from);
            // In walking order, as if set there while walking.
            let clefs = &mut self.tl.staves[s].clefs;
            let at = clefs.partition_point(|c| c.1 < seq);
            clefs.insert(at, (t, seq, clef));
        }
        for v in 0..self.tl.voices.len() {
            let part = self.tl.voices[v].part;
            for e in 0..self.tl.voices[v].events.len() {
                let Some(name) = self.tl.voices[v].events[e].staff_name.clone() else {
                    continue;
                };
                if let Some(s) = self.tl.parts[part]
                    .staves
                    .iter()
                    .copied()
                    .find(|s| self.tl.staves[*s].name.as_deref() == Some(name.as_str()))
                {
                    self.tl.voices[v].events[e].staff = s;
                }
            }
        }
    }

    // ---- lyrics ----------------------------------------------------------------------------------

    fn collect_syllables(
        &self,
        item: &'a Item,
        out: &mut Vec<crate::lyrics::Syl>,
        depth: usize,
    ) -> R<()> {
        if depth > MAX_DEPTH {
            return Err(ExportError::limit("music is nested too deeply"));
        }
        match item {
            Item::Lyrics(l) => collect_syllables_items(&l.items, out)?,
            // Words the parser read outside lyric mode.
            Item::Verbatim(v) if v.kind == "value" && v.lily.starts_with('"') => {
                crate::lyrics::push_word(&v.lily, out);
            }
            // A lyric block the parser could not read: its source, read in lyric mode.
            Item::Verbatim(v) if v.kind == "other" && v.lily.starts_with("\\lyricmode") => {
                crate::lyrics::push_lyric_block(&v.lily, out)?;
            }
            Item::Verbatim(v) if v.kind == "other" => {
                for w in v.lily.split_whitespace() {
                    crate::lyrics::push_word(w, out);
                }
            }
            // `\set ..`, `\markup` syllables and `\override LyricText.font-shape`.
            Item::Verbatim(v)
                if v.kind.starts_with("set:")
                    || (v.kind == "value" && v.lily.starts_with("\\markup"))
                    || (v.kind == "override" && v.lily.contains("LyricText")) =>
            {
                crate::lyrics::push_setting(&v.lily, out)?;
            }
            // `\skip 4` under `\lyricsto` skips one note, whatever its duration.
            Item::Skip(_) => crate::lyrics::push_word("_", out),
            Item::Note(n) => {
                if let Some(p) = &n.pitch {
                    crate::lyrics::push_word(
                        &ariolos_score::vocab::pitch_name(p.step, p.alter),
                        out,
                    );
                }
            }
            Item::Seq(g) | Item::Sim(g) => {
                for it in &g.items {
                    self.collect_syllables(it, out, depth + 1)?;
                }
            }
            Item::Ref(r) => {
                if let Some(v) = self.vars.get(r.name.as_str()) {
                    self.collect_syllables(v, out, depth + 1)?;
                }
            }
            Item::Repeat(r) => {
                let unfold = r.kind == "unfold";
                let n = if unfold {
                    r.count.unwrap_or(1).clamp(1, 100) as u32
                } else {
                    1
                };
                let mut body = Vec::new();
                self.collect_syllables(&r.music, &mut body, depth + 1)?;
                let mut alts = Vec::new();
                for alt in r.alternatives.iter().flatten() {
                    let mut syl = Vec::new();
                    self.collect_syllables(alt, &mut syl, depth + 1)?;
                    if !syl.is_empty() {
                        alts.push(syl);
                    }
                }
                crate::lyrics::push_repeat(out, &body, &alts, unfold, n)?;
            }
            Item::Lyricsto(l) => self.collect_syllables(&l.music, out, depth + 1)?,
            Item::Context(c) => self.collect_syllables(&c.music, out, depth + 1)?,
            _ => {}
        }
        Ok(())
    }

    fn finish_lyrics(&mut self) -> R<()> {
        let lines = std::mem::take(&mut self.lyric_lines);
        let above = std::mem::take(&mut self.lyric_above);
        let mut verses: HashMap<(usize, bool), u32> = HashMap::new();
        for (index, line) in lines.into_iter().enumerate() {
            if above.contains(&index) {
                // Mark the syllables this line places.
                let before: Vec<Vec<usize>> = self
                    .tl
                    .voices
                    .iter()
                    .map(|v| v.events.iter().map(|e| e.lyrics.len()).collect())
                    .collect();
                self.finish_lyric_line(line, &mut verses)?;
                for (v, counts) in before.iter().enumerate() {
                    for (e, &n) in counts.iter().enumerate() {
                        for l in self.tl.voices[v].events[e].lyrics.iter_mut().skip(n) {
                            l.above = true;
                        }
                    }
                }
            } else {
                self.finish_lyric_line(line, &mut verses)?;
            }
        }
        self.move_null_voice_lyrics();
        Ok(())
    }

    /// A NullVoice is not printed: each of its syllables goes to a printed note starting at
    /// the same moment on its staff (stem up first, then the first voice), else to the note
    /// sounding then that has no syllable of that verse yet.
    fn move_null_voice_lyrics(&mut self) {
        let n = self.tl.voices.len();
        for nv in 0..n {
            if !self.tl.voices[nv].null {
                continue;
            }
            for e in 0..self.tl.voices[nv].events.len() {
                if self.tl.voices[nv].events[e].lyrics.is_empty() {
                    continue;
                }
                let (at, staff) = {
                    let ev = &self.tl.voices[nv].events[e];
                    (ev.onset, ev.staff)
                };
                let lyrics = std::mem::take(&mut self.tl.voices[nv].events[e].lyrics);
                let printed = |ev: &Event| {
                    ev.staff == staff
                        && ev.grace.is_none()
                        && !ev.continuation
                        && matches!(ev.kind, EvKind::Note(_))
                };
                let mut starting: Option<(bool, usize, usize)> = None;
                let mut sounding: Option<(Q, usize, usize)> = None;
                for v in (0..n).filter(|v| !self.tl.voices[*v].null) {
                    for (k, ev) in self.tl.voices[v].events.iter().enumerate() {
                        if !printed(ev) {
                            continue;
                        }
                        if ev.onset == at {
                            let down = ev.stem != Some(Dir::Up);
                            // A stem-up voice wins over one that is not.
                            if starting.is_none_or(|(d, _, _)| !down && d) {
                                starting = Some((down, v, k));
                            }
                        } else if ev.onset < at
                            && ev.onset.add(ev.dur).is_ok_and(|end| end > at)
                            && !ev
                                .lyrics
                                .iter()
                                .any(|l| lyrics.iter().any(|m| m.verse == l.verse))
                            && sounding.is_none_or(|(o, _, _)| ev.onset > o)
                        {
                            sounding = Some((ev.onset, v, k));
                        }
                    }
                }
                let target = starting
                    .map(|(_, v, k)| (v, k))
                    .or(sounding.map(|(_, v, k)| (v, k)));
                if let Some((v, k)) = target {
                    self.tl.voices[v].events[k].lyrics.extend(lyrics);
                }
            }
        }
    }

    /// The counter that numbers a voice's lyric lines: its own, or its staff's when the staff
    /// holds a NullVoice (whose syllables go to the staff's printed notes), so that no two
    /// lines meet on a note with the same number.
    fn verse_key(&self, v: VoiceId) -> (usize, bool) {
        let home = self.tl.voices[v].home;
        if self.tl.voices.iter().any(|o| o.null && o.home == home) {
            (home, true)
        } else {
            (v, false)
        }
    }

    fn finish_lyric_line(
        &mut self,
        line: LyricLine,
        verses: &mut HashMap<(usize, bool), u32>,
    ) -> R<()> {
        let v = match &line.target {
            LyricTarget::Named(n) => match self.find_voice(n) {
                Some(v) => v,
                None => return Ok(()),
            },
            LyricTarget::Voice(v) => *v,
            LyricTarget::Timed { staff, start } => {
                let Some(staff) = *staff else {
                    return Ok(());
                };
                let Some(v) = self.tl.staves[staff]
                    .implicit_voice
                    .or_else(|| self.tl.voices.iter().position(|v| v.home == staff))
                else {
                    return Ok(());
                };
                let verse = verses.entry(self.verse_key(v)).or_insert(0);
                *verse += 1;
                let verse = *verse;
                return crate::lyrics::assign_timed(
                    &mut self.tl.voices[v].events,
                    &line.syllables,
                    *start,
                    verse,
                );
            }
        };
        // `\with { associatedVoice = .. }` names the voice the line starts with, before
        // the one of `\lyricsto`.
        let v = line
            .prefer
            .as_deref()
            .and_then(|n| self.find_voice(n))
            .unwrap_or(v);
        // The voices the line moves to (`\set associatedVoice`).
        let mut ids = vec![v];
        let mut named: HashMap<&str, usize> = HashMap::new();
        for n in line.syllables.iter().filter_map(|s| s.voice()) {
            if let Some(id) = self.find_voice(n) {
                named.insert(n, id);
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
        // A line on several voices takes a number free in each of them.
        let keys: Vec<(usize, bool)> = ids.iter().map(|&id| self.verse_key(id)).collect();
        let verse = keys
            .iter()
            .map(|k| verses.get(k).copied().unwrap_or(0))
            .max()
            .unwrap_or(0)
            + 1;
        for k in keys {
            verses.insert(k, verse);
        }
        let voices: Vec<(usize, Vec<crate::lyrics::Slot>)> = ids
            .iter()
            .map(|&id| {
                let voice = &self.tl.voices[id];
                (id, crate::lyrics::slots(&voice.events, &voice.branches))
            })
            .collect();
        let resolve = |n: &str| named.get(n).copied();
        let placed =
            crate::lyrics::place_line(&voices, &resolve, &line.syllables, verse, line.graces);
        for (id, e, l) in placed {
            self.tl.voices[id].events[e].lyrics.push(l);
        }
        Ok(())
    }
}

/// A drum note at its place in the staff, counted from the middle line, and the script of
/// its playing sign.
fn drum_head(token: &str, src: Option<usize>) -> R<(Head, Option<Post>)> {
    let d =
        crate::drums::drum(token).ok_or_else(|| ExportError::unsupported("unknown drum name"))?;
    let index = 4 * 7 + 6 + d.position;
    let script = d.script.map(|(name, dir)| Post::Articulation {
        name: name.to_string(),
        dir,
    });
    let head = Head {
        pitch: SPitch {
            step: index.rem_euclid(7) as u8,
            alter: 0,
            octave: index.div_euclid(7) as i8,
        },
        accidental: None,
        tie_post: false,
        tie_start: false,
        tie_stop: false,
        repeat_tie: false,
        repeat_tie_dir: None,
        let_ring: false,
        let_ring_dir: None,
        src,
        transposed: false,
        fingerings: Vec::new(),
        parenthesized: false,
        tie_respelled: false,
        drum: Some((d.name, d.midi, d.notehead)),
        notehead: None,
        harmonic: false,
        hide_accidental: false,
    };
    Ok((head, script))
}

fn ev_src_of_chord(ev: &Event) -> Option<usize> {
    match &ev.kind {
        EvKind::Note(h) => h.first().and_then(|h| h.src),
        _ => None,
    }
}

fn tremolo_marks(value: u32, written: &Option<Written>) -> u32 {
    // `c2:32` draws as many strokes as a 32nd has beams, minus the note's own flags.
    if value == 0 {
        return 3;
    }
    let strokes = NoteType::Frac(value.max(8)).beams();
    let own = written.map(|w| w.ty.beams()).unwrap_or(0);
    strokes.saturating_sub(own).max(1)
}

/// The written value for a sounding length, when one note value with dots expresses it.
pub fn written_for(len: Q) -> Option<Written> {
    let bases = [
        (NoteType::Maxima, Q::int(8)),
        (NoteType::Long, Q::int(4)),
        (NoteType::Breve, Q::int(2)),
    ];
    let mut candidates: Vec<(NoteType, Q)> = bases.to_vec();
    for n in [1u32, 2, 4, 8, 16, 32, 64, 128, 256, 512, 1024] {
        candidates.push((NoteType::Frac(n), Q::new(1, i128::from(n)).ok()?));
    }
    for (ty, base) in candidates {
        let mut total = base;
        let mut add = base;
        for dots in 0..4u8 {
            if total == len {
                return Some(Written { ty, dots });
            }
            add = add.mul(Q::new(1, 2).ok()?).ok()?;
            total = total.add(add).ok()?;
        }
    }
    None
}

fn symbols_of(item: &Item) -> Vec<String> {
    match item {
        Item::Verbatim(v) => text::tag_symbols(&v.lily),
        _ => Vec::new(),
    }
}

fn collect_syllables_items(items: &[Syllable], out: &mut Vec<crate::lyrics::Syl>) -> R<()> {
    let refs: Vec<&Syllable> = items.iter().collect();
    crate::lyrics::syllables(&refs, out)
}

enum BodyItem<'a> {
    Plain(&'a Item),
    /// `\volta n {..}` inside the body: printed, played only on the listed passes.
    Volta(Vec<u32>, &'a Item),
    /// `\unfolded {..}`: played only when the repeat is unfolded.
    Unfolded(&'a Item),
}

/// One alternative: its `\volta` numbers, its music and, for `\volta 2 \volta #'() {..}`,
/// the passes its music is played on.
struct Alt<'a> {
    numbers: Option<Vec<u32>>,
    music: &'a Item,
    plays: Option<Vec<u32>>,
}

type Alternatives<'a> = Vec<Alt<'a>>;

/// How many music items after a context belong to it: `\new Staff \unfoldRepeats { .. }`
/// keeps the function as the context's music and its argument as the next item.
fn context_args(item: &Item) -> usize {
    let mut cur = item;
    for _ in 0..MAX_DEPTH {
        let Item::Context(c) = cur else {
            break;
        };
        if matches!(c.context.as_str(), "ChordNames" | "FiguredBass" | "Lyrics") {
            return 0;
        }
        cur = &c.music;
        if !matches!(cur, Item::Context(_)) {
            return match cur {
                Item::Verbatim(v) if v.kind == "pitch_function" => 1,
                Item::Verbatim(v) => match v.kind.strip_prefix("command:") {
                    Some("tag" | "keepWithTag" | "removeWithTag" | "pushToTag" | "appendToTag") => {
                        1
                    }
                    _ => 0,
                },
                Item::Command(c) => match c.name.as_str() {
                    "unfoldRepeats" | "unfolded" | "void" => 1,
                    "tag" | "keepWithTag" | "removeWithTag" | "pushToTag" | "appendToTag" => 2,
                    _ => 0,
                },
                _ => 0,
            };
        }
    }
    0
}

/// The items `context_args` gives the context, and the list positions they take (comments
/// between them included).
fn context_tail<'b>(item: &Item, rest: impl Iterator<Item = &'b Item>) -> (Vec<&'b Item>, usize) {
    let want = context_args(item);
    let mut out = Vec::new();
    let mut used = 0;
    for it in rest {
        if out.len() == want {
            break;
        }
        used += 1;
        if !matches!(it, Item::Comment(_)) {
            out.push(it);
        }
    }
    (out, used)
}

/// Numbers of `\volta 1,2`; the parser keeps `,2` as a separate verbatim item.
fn volta_numbers<'b>(lily: &str, following: impl Iterator<Item = &'b Item>) -> (Vec<u32>, usize) {
    let mut text: String = text::command_args(lily).join(" ");
    let mut used = 0;
    for it in following {
        match it {
            Item::Verbatim(v) if v.kind == "other" && v.lily.starts_with(',') => {
                text.push_str(&v.lily);
                used += 1;
            }
            _ => break,
        }
    }
    let nums = text
        .split([',', ' '])
        .filter_map(|n| n.trim().parse().ok())
        .collect();
    (nums, used)
}

/// Body items and alternatives of a repeat, in both spellings: `\alternative` after the
/// repeat and LilyPond 2.24's `\alternative` inside its body.
fn split_repeat(r: &Repeat) -> (Vec<BodyItem<'_>>, Alternatives<'_>) {
    let mut body = Vec::new();
    let mut alts = Vec::new();
    match &*r.music {
        Item::Seq(g) => {
            let items = &g.items;
            let mut i = 0;
            while i < items.len() {
                match &items[i] {
                    Item::Command(c) if c.name == "alternative" => {
                        if let Some(alt) = items.get(i + 1) {
                            match alt {
                                Item::Seq(g2) => collect_alternatives(&g2.items, &mut alts),
                                other => alts.push(Alt {
                                    numbers: None,
                                    music: other,
                                    plays: None,
                                }),
                            }
                        }
                        i += 2;
                    }
                    Item::Command(c) if c.name == "unfolded" => {
                        if let Some(m) = items.get(i + 1) {
                            body.push(BodyItem::Unfolded(m));
                        }
                        i += 2;
                    }
                    Item::Verbatim(v) if v.kind == "command:volta" => {
                        let (nums, used) = volta_numbers(&v.lily, items[i + 1..].iter());
                        if let Some(m) = items.get(i + 1 + used) {
                            body.push(BodyItem::Volta(nums, m));
                        }
                        i += 2 + used;
                    }
                    it => {
                        body.push(BodyItem::Plain(it));
                        i += 1;
                    }
                }
            }
        }
        other => body.push(BodyItem::Plain(other)),
    }
    if let Some(list) = &r.alternatives {
        collect_alternatives(list, &mut alts);
    }
    (body, alts)
}

/// The alternative LilyPond plays on pass `pass` of `count` (`alts` is not empty).
fn pass_alternative(alts: &Alternatives<'_>, pass: u32, count: u32) -> usize {
    let k = alts.len() as u32;
    alts.iter()
        .position(|a| a.numbers.as_ref().is_some_and(|n| n.contains(&pass)))
        .unwrap_or_else(|| pass.saturating_sub(count.saturating_sub(k) + 1).min(k - 1) as usize)
}

/// `{a} {b}` or `\volta 1 {a} \volta 2 {b}`: one alternative per music item.
fn collect_alternatives<'a>(items: &'a [Item], out: &mut Alternatives<'a>) {
    let mut i = 0;
    while i < items.len() {
        match &items[i] {
            Item::Verbatim(v) if v.kind == "command:volta" => {
                let (nums, used) = volta_numbers(&v.lily, items[i + 1..].iter());
                let mut j = i + 1 + used;
                // `\volta 2 \volta #'() {..}`: the inner \volta says when the music plays.
                let mut plays = None;
                if let Some(Item::Verbatim(w)) = items.get(j) {
                    if w.kind == "command:volta" {
                        let (inner, used) = volta_numbers(&w.lily, items[j + 1..].iter());
                        plays = Some(inner);
                        j += 1 + used;
                    }
                }
                if let Some(m) = items.get(j) {
                    out.push(Alt {
                        numbers: Some(nums),
                        music: m,
                        plays,
                    });
                }
                i = j + 1;
            }
            Item::Comment(_) | Item::Barcheck(_) => i += 1,
            other => {
                out.push(Alt {
                    numbers: None,
                    music: other,
                    plays: None,
                });
                i += 1;
            }
        }
    }
}

fn flatten_events<'a>(item: &'a Item, out: &mut Vec<&'a Item>, depth: usize) {
    if depth > 16 {
        return;
    }
    match item {
        Item::Note(_) | Item::Chord(_) | Item::Rest(_) | Item::Skip(_) => out.push(item),
        Item::Seq(g) => {
            for it in &g.items {
                flatten_events(it, out, depth + 1);
            }
        }
        _ => {}
    }
}

fn item_dur(item: &Item) -> Option<&Duration> {
    match item {
        Item::Note(n) => Some(&n.dur),
        Item::Chord(c) => Some(&c.dur),
        Item::Rest(r) => Some(&r.dur),
        Item::Skip(s) => Some(&s.dur),
        _ => None,
    }
}

/// `f'4` -> (`f`, `'`): the note name and octave marks of a verbatim note.
pub fn note_text_parts(text: &str, names: NoteNames) -> Option<(String, String)> {
    parse_note_text(text, names)?;
    let t = text.trim().trim_start_matches([')', '(', '~', '[', ']']);
    let name_end = t.find(|c: char| !(c.is_ascii_lowercase() || c == '-'))?;
    let rest = &t[name_end..];
    let marks_end = rest
        .find(|c: char| c != '\'' && c != ',')
        .unwrap_or(rest.len());
    Some((t[..name_end].to_string(), rest[..marks_end].to_string()))
}

/// `f'4`, `cs''8.` -> pitch and duration.
fn parse_note_text(text: &str, names: NoteNames) -> Option<(Pitch, Duration)> {
    let t = text.trim().trim_start_matches([')', '(', '~', '[', ']']);
    let split = t.find(|c: char| c.is_ascii_digit() || c == '\\')?;
    let (p, d) = t.split_at(split);
    let sp = text::pitch_token(p, names)?;
    let dur = parse_duration_text(d)?;
    let step = [
        Step::C,
        Step::D,
        Step::E,
        Step::F,
        Step::G,
        Step::A,
        Step::B,
    ][usize::from(sp.step)];
    let pitch = Pitch {
        step,
        alter: ariolos_score::model::Alter::from_halves(sp.alter)?,
        octave: Some(sp.octave),
    };
    Some((pitch, dur))
}

fn parse_duration_text(text: &str) -> Option<Duration> {
    let t = text.trim();
    let digits_end = t.find(|c: char| !c.is_ascii_digit()).unwrap_or(t.len());
    let (base, rest) = if digits_end > 0 {
        let n: u32 = t[..digits_end].parse().ok()?;
        if !n.is_power_of_two() || n > 128 {
            return None;
        }
        (Base::Fraction(n as u8), &t[digits_end..])
    } else if let Some(r) = t.strip_prefix("\\breve") {
        (Base::Breve, r)
    } else if let Some(r) = t.strip_prefix("\\longa") {
        (Base::Longa, r)
    } else {
        return None;
    };
    let dots = rest.chars().take_while(|c| *c == '.').count();
    if dots != rest.len() {
        return None;
    }
    Some(Duration {
        base,
        dots: ariolos_score::model::Dots::new(dots as u8),
        scale: None,
    })
}

/// `^x` / `_x` / `-x`: the direction and the rest.
/// `\override StaffSymbol.line-count = #n` (also `Staff.StaffSymbol`): n from 0 to 32.
fn line_count(lily: &str) -> Option<u32> {
    let rest = lily.trim().strip_prefix("\\override")?.trim();
    let rest = rest.strip_prefix("Staff.").unwrap_or(rest);
    let value = rest.strip_prefix("StaffSymbol.line-count")?.trim();
    let n: u32 = value
        .strip_prefix('=')?
        .trim()
        .trim_start_matches('#')
        .parse()
        .ok()?;
    (n <= 32).then_some(n)
}

/// A beat structure written as `2,2,3` or `#'(2 2 3)`: positive group sizes, at most 64.
fn number_list(text: &str) -> Option<Vec<i64>> {
    let body = text.trim().trim_start_matches("#'").trim_start_matches('#');
    let body = body.trim().trim_start_matches('(').trim_end_matches(')');
    let mut out = Vec::new();
    for part in body.split(|c: char| c == ',' || c.is_whitespace()) {
        if part.is_empty() {
            continue;
        }
        let n: i64 = part.parse().ok()?;
        if !(1..=1024).contains(&n) || out.len() >= 64 {
            return None;
        }
        out.push(n);
    }
    (!out.is_empty()).then_some(out)
}

/// Whether text the parser kept is a chord it could not read: `<` first (not `<<`), after the
/// commands glued before it (`\grace<`, `\acciaccatura<`).
fn chord_text(lily: &str) -> bool {
    let mut t = lily;
    while let Some(rest) = t.strip_prefix('\\') {
        let after = rest.trim_start_matches(|c: char| c.is_ascii_alphabetic());
        if after.len() == rest.len() {
            break;
        }
        t = after;
    }
    t.starts_with('<') && !t.starts_with("<<")
}

fn split_dir(text: &str) -> (Option<Dir>, &str) {
    let t = text.trim();
    match t.chars().next() {
        Some('^') => (Some(Dir::Up), t[1..].trim_start()),
        Some('_') => (Some(Dir::Down), t[1..].trim_start()),
        Some('-') => (None, t[1..].trim_start()),
        _ => (None, t),
    }
}

/// `\finger "4-5"`, `\finger 3` or `\finger \markup { .. }`: the fingering text. A digit may
/// follow the name with no space (`\finger3`), as LilyPond and `vocab::finger_post` read it.
pub(crate) fn finger_text(body: &str) -> Option<String> {
    let arg = body.strip_prefix("\\finger")?;
    if !arg.starts_with(char::is_whitespace)
        && !arg.starts_with(['"', '#'])
        && !arg.starts_with(|c: char| c.is_ascii_digit())
    {
        return None;
    }
    let arg = arg.trim().trim_start_matches('#');
    let text = if arg.starts_with('"') {
        text::unquote(arg)
    } else if arg.starts_with("\\markup") {
        let (runs, _) = text::markup_runs(arg);
        runs.iter()
            .map(|r| r.text.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    } else if !arg.is_empty() && arg.chars().all(|c| c.is_ascii_digit()) {
        arg.to_string()
    } else {
        return None;
    };
    (!text.is_empty()).then_some(text)
}

fn with_dir(post: Post, d: Option<Dir>) -> Post {
    let Some(d) = d else {
        return post;
    };
    match post {
        Post::Dynamic { value, .. } => Post::Dynamic {
            value,
            dir: Some(d),
        },
        Post::Hairpin { value, .. } => Post::Hairpin {
            value,
            dir: Some(d),
        },
        Post::Articulation { name, .. } => Post::Articulation { name, dir: Some(d) },
        Post::Fingering { value, .. } => Post::Fingering {
            value,
            dir: Some(d),
        },
        Post::Markup { lily, .. } => Post::Markup { lily, dir: Some(d) },
        other => other,
    }
}

/// A single post-event written as text: `\p`, `-\p`, `^\<`, `\!`, `-.`.
fn parse_post_text(text: &str) -> Option<Post> {
    let t = text.trim();
    let (dir, body) = match t.chars().next()? {
        '^' => (Some(Dir::Up), &t[1..]),
        '_' => (Some(Dir::Down), &t[1..]),
        '-' => (None, &t[1..]),
        _ => (None, t),
    };
    let body = body.trim();
    if body.len() < t.len() {
        let abbrev = match body {
            "." => Some("staccato"),
            ">" => Some("accent"),
            "-" => Some("tenuto"),
            "^" => Some("marcato"),
            "+" => Some("stopped"),
            "!" => Some("staccatissimo"),
            "_" => Some("portato"),
            _ => None,
        };
        if let Some(name) = abbrev {
            return Some(Post::Articulation {
                name: name.to_string(),
                dir,
            });
        }
    }
    let name = body.strip_prefix('\\')?;
    match name {
        "<" | ">" | "!" | "cr" | "decr" | "cresc" | "decresc" | "dim" | "endcr" | "enddecr"
        | "endcresc" | "enddim" | "enddecresc" => Some(Post::Hairpin {
            value: name.to_string(),
            dir,
        }),
        n if posts::is_dynamic(n) => Some(Post::Dynamic {
            value: n.to_string(),
            dir,
        }),
        n if n.chars().all(|c| c.is_ascii_alphabetic()) => Some(Post::Articulation {
            name: n.to_string(),
            dir,
        }),
        _ => None,
    }
}
