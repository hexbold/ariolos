//! The score model from the built streams.

use std::collections::{BTreeMap, HashMap};

use ariolos_score::model::{
    Bar, Bare, BlockAssign, BlockItem, BlockTag, Command, Comment, Context, ContextKeyword,
    DrumMode, FormatId, Group, Item, Lyricsto, Measure, Ref, ScoreBlock, ScoreEntry, ScoreHead,
    ScoreItems, StructuredBar, Top, TopBlock, TopHead, True, VersionOne,
};
use ariolos_score::printer::quote;
use ariolos_score::vocab::dur_text;
use ariolos_score::Score;

use crate::builder::Builder;
use crate::pitch::key_name;
use crate::tables::NUM_WORDS;
use crate::text::{clean_text, int_or, strip_space};
use crate::types::{EvId, HeaderInfo, PartId, StreamId};
use crate::LILYPOND_VERSION;

fn assign(name: &str, value: String) -> BlockItem {
    BlockItem::Assign(BlockAssign {
        name: name.to_string(),
        value,
    })
}

fn new_context(context: &str, name: Option<&str>, music: Item) -> Item {
    Item::Context(Context {
        keyword: ContextKeyword::New,
        context: context.to_string(),
        name: name.map(str::to_string),
        with: None,
        music: Box::new(music),
    })
}

fn reference(name: &str) -> Item {
    Item::Ref(Ref {
        name: name.to_string(),
    })
}

/// The `\header` items: title, creators, rights (`copyright`), no tagline.
pub fn header_items(header: &HeaderInfo) -> Vec<BlockItem> {
    let mut hdr = Vec::new();
    if let Some(title) = &header.title {
        hdr.push(assign("title", quote(title)));
    }
    for (creator, name) in &header.creators {
        hdr.push(assign(creator.field(), quote(name)));
    }
    if let Some(rights) = &header.rights {
        hdr.push(assign("copyright", quote(rights)));
    }
    hdr.push(assign("tagline", "##f".to_string()));
    hdr
}

/// Head (notes block, header), measures, tail (lyric variables, assemblies, the
/// score block). Returns the model and staff name -> part id.
pub fn assemble(
    b: &mut Builder<'_>,
    lyric_vars: Vec<Top>,
    header: &HeaderInfo,
) -> (Score, BTreeMap<String, String>) {
    let hdr = header_items(header);
    // the notes block goes first: comments right before a bar variable would become its comments
    let mut head = notes_block(b);
    head.push(Top::Block(TopBlock {
        head: TopHead::Header,
        items: hdr,
    }));

    // Each stream's events by measure (a stream's timeline only grows while filling it), as
    // `[e for e in st.events if e.measure == mi]` gives them.
    let by_measure: Vec<Vec<Vec<EvId>>> = (0..b.streams.len())
        .map(|st| {
            let stream = &b.streams[st];
            let arena = &b.parts[stream.part].events;
            let mut out = vec![Vec::new(); b.n];
            for &e in &stream.events {
                if let Some(slot) = out.get_mut(arena[e].measure) {
                    slot.push(e);
                }
            }
            out
        })
        .collect();
    // A drum staff with several voices is one stream, its bars `<< { } \\ { } >>`: strict
    // notation writes no `\new DrumVoice` (`drums.voice`).
    let drum_voices = drum_voices(b);
    let merged: Vec<StreamId> = drum_voices.values().flatten().copied().collect();
    // a merged drum stream's commands at each bar line (bar label -> items), which its
    // assembly holds: the parser reads a drum bar with voices whole, so nothing moves them
    let mut drum_heads: HashMap<StreamId, HashMap<String, Vec<Item>>> = HashMap::new();
    let mut measures = Vec::with_capacity(b.n);
    for mi in 0..b.n {
        let mut bars = BTreeMap::new();
        for (st, evs) in by_measure.iter().enumerate() {
            if merged.contains(&st) {
                continue;
            }
            let mut items = b.bar_items(st, mi, &evs[mi]);
            if let Some(others) = drum_voices.get(&st) {
                let mut voices = vec![(b.head_len(st, mi), items)];
                for &o in others {
                    voices.push((b.head_len(o, mi), b.bar_items(o, mi, &by_measure[o][mi])));
                }
                let (head, bar) = drum_bar(voices);
                if !head.is_empty() {
                    let label = b.labels[mi].clone();
                    drum_heads.entry(st).or_default().insert(label, head);
                }
                items = bar;
            }
            let stream = &b.streams[st];
            let comments = (st == 0).then(|| vec![format!(" === BAR {} ===", b.labels[mi])]);
            let bar = StructuredBar {
                comments,
                trailing_comment: None,
                mode: stream.drum.then_some(DrumMode),
                items,
            };
            bars.insert(stream.name.clone(), Bar::Structured(bar));
        }
        measures.push(Measure {
            label: b.labels[mi].clone(),
            bars,
        });
    }

    let mut tail: Vec<Top> = lyric_vars;
    let signs = b.bar_signs();
    for st in 0..b.streams.len() {
        if !merged.contains(&st) {
            let mut assembly = b.assembly(st);
            if let (Some(heads), Top::Assign(a)) = (drum_heads.get(&st), &mut assembly) {
                place_heads(&mut a.value, heads);
            }
            if let (0, Top::Assign(a)) = (st, &mut assembly) {
                place_signs(&mut a.value, &signs, &b.labels);
            }
            tail.push(assembly);
        }
    }

    let mut staff_parts = BTreeMap::new();
    let mut top = Vec::new();
    let lyr_by_stream: HashMap<String, BTreeMap<String, String>> = b
        .streams
        .iter()
        .map(|st| (st.name.clone(), st.lyrics.clone()))
        .collect();
    // part id -> index of its group (the first group naming it that has two parts here)
    let mut grouped: HashMap<&str, usize> = HashMap::new();
    for (gi, g) in b.groups.iter().enumerate() {
        let members: Vec<&str> = b
            .parts
            .iter()
            .filter(|p| g.listed.contains(&p.listed))
            .map(|p| p.pid.as_str())
            .collect();
        if members.len() >= 2 {
            for pid in members {
                grouped.entry(pid).or_insert(gi);
            }
        }
    }
    let mut done_groups = Vec::new();
    for p in 0..b.parts.len() {
        match grouped.get(b.parts[p].pid.as_str()) {
            Some(&gi) => {
                if done_groups.contains(&gi) {
                    continue;
                }
                done_groups.push(gi);
                let mut inner = Vec::new();
                for q in 0..b.parts.len() {
                    if grouped.get(b.parts[q].pid.as_str()) == Some(&gi) {
                        inner.extend(part_nodes(b, q, &lyr_by_stream, &mut staff_parts));
                    }
                }
                let ctx = if b.groups[gi].symbol == "brace" {
                    "GrandStaff"
                } else {
                    "StaffGroup"
                };
                top.push(new_context(ctx, None, Item::Sim(Group { items: inner })));
            }
            None => top.extend(part_nodes(b, p, &lyr_by_stream, &mut staff_parts)),
        }
    }
    let score_block = |head| {
        ScoreEntry::Block(ScoreBlock {
            kind: BlockTag,
            head,
            items: Vec::new(),
        })
    };
    tail.push(Top::Score(ScoreItems {
        items: vec![
            ScoreEntry::Item(Item::Sim(Group { items: top })),
            score_block(ScoreHead::Layout),
            score_block(ScoreHead::Midi),
        ],
    }));
    let model = Score {
        format: FormatId,
        version: VersionOne,
        lilypond_version: Some(LILYPOND_VERSION.to_string()),
        head,
        streams: (0..b.streams.len())
            .filter(|st| !merged.contains(st))
            .map(|st| b.streams[st].name.clone())
            .collect(),
        measures,
        tail,
    };
    (model, staff_parts)
}

/// The streams of each drum staff with more than one, by its first stream: the others,
/// which its bars hold as voices.
fn drum_voices(b: &Builder<'_>) -> BTreeMap<StreamId, Vec<StreamId>> {
    let mut out = BTreeMap::new();
    for part in b.parts.iter().filter(|p| p.percussion) {
        for sts in part.staff_streams.values() {
            if let [first, others @ ..] = sts.as_slice() {
                if !others.is_empty() {
                    out.insert(*first, others.to_vec());
                }
            }
        }
    }
    out
}

/// One bar of a drum staff from the items of its voices, each with the number of items at
/// its start that come from the bar line (time, pickup and the like): the first voice's are
/// returned apart, for the assembly; the others' time and pickup go (every voice states them),
/// anything else of theirs opens its voice. The bar is `<< { … } \\ { … } >>`, or the first
/// voice alone where the others hold only spacers and the first no note (`R1`).
fn drum_bar(voices: Vec<(usize, Vec<Item>)>) -> (Vec<Item>, Vec<Item>) {
    let is_note = |it: &Item| !matches!(it, Item::Skip(_) | Item::Rest(_) | Item::Mrest(_));
    let mut voices = voices.into_iter();
    let Some((head, mut first)) = voices.next() else {
        return (Vec::new(), Vec::new());
    };
    let body = first.split_off(head.min(first.len()));
    let others: Vec<Vec<Item>> = voices
        .map(|(head, items)| {
            items
                .into_iter()
                .enumerate()
                .filter(|(i, it)| {
                    *i >= head
                        || !matches!(it, Item::Time(_) | Item::Partial(_) | Item::Verbatim(_))
                })
                .map(|(_, it)| it)
                .collect()
        })
        .collect();
    let silent = others
        .iter()
        .all(|v| v.iter().all(|it| matches!(it, Item::Skip(_))));
    if silent && !body.iter().any(is_note) {
        return (first, body);
    }
    let mut sim = vec![Item::Seq(Group { items: body })];
    for v in others {
        sim.push(Item::VoiceSep(Bare {}));
        sim.push(Item::Seq(Group { items: v }));
    }
    (first, vec![Item::Sim(Group { items: sim })])
}

/// Puts the segno and coda signs of [`Builder::bar_signs`] (bar index -> items) into the first
/// assembly: before the reference of their bar, after the last one at index `labels.len()`.
fn place_signs(music: &mut Item, signs: &BTreeMap<usize, Vec<Item>>, labels: &[String]) {
    let mut heads = HashMap::new();
    for (&k, items) in signs {
        match labels.get(k) {
            Some(label) => {
                heads.insert(label.clone(), items.clone());
            }
            None => {
                if let Item::Seq(g) = music {
                    g.items.extend(items.iter().cloned());
                }
            }
        }
    }
    place_heads(music, &heads);
}

/// Puts `heads` (bar label -> items) before the bar references of an assembly, inside its
/// repeats and endings too.
fn place_heads(music: &mut Item, heads: &HashMap<String, Vec<Item>>) {
    let items = match music {
        Item::Seq(g) => &mut g.items,
        Item::Repeat(r) => {
            place_heads(&mut r.music, heads);
            for alt in r.alternatives.iter_mut().flatten() {
                place_heads(alt, heads);
            }
            return;
        }
        _ => return,
    };
    let mut out = Vec::with_capacity(items.len());
    for mut it in std::mem::take(items) {
        if let Item::BarRef(r) = &it {
            if let Some(h) = heads.get(&r.label) {
                out.extend(h.iter().cloned());
            }
        }
        place_heads(&mut it, heads);
        out.push(it);
    }
    *items = out;
}

/// The COMPOSITION NOTES comment lines (key at sounding pitch): the key
/// the bars write at the start, which is every pitched part's (`one_key`).
pub fn notes_block(b: &Builder<'_>) -> Vec<Top> {
    let first_key = b
        .parts
        .iter()
        .filter(|p| !p.percussion)
        .find_map(|p| {
            let sts = p.staff_streams.values().next()?;
            sts.iter().find_map(|&st| {
                let head = b.streams[st].starts.get(&0)?;
                head.iter().rev().find_map(|it| match it {
                    Item::Key(k) => Some(k),
                    _ => None,
                })
            })
        })
        .map(|k| {
            let alter = i64::from(k.tonic.alter.halves()) / 2;
            format!("{} {}", key_name(k.tonic.step, alter), k.mode)
        });
    let nom = &b.nominal[0];
    let time = match &nom.spec {
        Some((nums, den)) => {
            let sum: i128 = nums.iter().map(|&n| i128::from(n)).sum();
            format!("{sum}/{den}")
        }
        None => nom.total.to_string(),
    };
    let mut tempo = String::new();
    let first = &b.streams[0];
    let lead = first.starts.get(&0).map(Vec::as_slice).unwrap_or(&[]);
    let pre = match first.events.first() {
        Some(&e) => b.parts[first.part].events[e].pre.as_slice(),
        None => &[],
    };
    for it in lead.iter().chain(pre) {
        if let Item::Tempo(t) = it {
            let metro = match &t.unit {
                Some(unit) => {
                    let bpm = t.bpm.as_ref().expect("a tempo unit comes with its bpm");
                    format!("{} = {}", dur_text(unit), bpm.values()[0])
                }
                None => String::new(),
            };
            let text = format!("{} {metro}", t.text.as_deref().unwrap_or(""));
            tempo = strip_space(&text).to_string();
            break;
        }
    }
    let instr = b
        .parts
        .iter()
        .map(|p| clean_text(&p.display, 40))
        .collect::<Vec<_>>()
        .join(", ");
    let instr: String = instr.chars().take(200).collect();
    let bars = b.n - usize::from(b.pickup);
    let lines = [
        format!(" {}", "=".repeat(76)),
        "                         COMPOSITION NOTES".to_string(),
        format!(" {}", "=".repeat(76)),
        format!(
            " Style:       Imported from {}",
            clean_text(&b.source_label, 40)
        ),
        format!(" Key:         {}", first_key.as_deref().unwrap_or("none")),
        format!(" Time:        {time}"),
        format!(
            " Tempo:       {}",
            if tempo.is_empty() {
                "not stated"
            } else {
                &tempo
            }
        ),
        format!(
            " Instruments: {}",
            if instr.is_empty() { "-" } else { &instr }
        ),
        format!(
            " Form:        {bars} bars{}",
            if b.pickup { " after a pickup" } else { "" }
        ),
    ];
    let last = lines.len() - 1;
    lines
        .into_iter()
        .enumerate()
        .map(|(i, text)| {
            Top::Comment(Comment {
                text,
                block: None,
                blank_after: (i == last).then_some(True),
            })
        })
        .collect()
}

/// The staff contexts of one part (staves, voices, lyrics).
pub fn part_nodes(
    b: &Builder<'_>,
    p: PartId,
    lyr_by_stream: &HashMap<String, BTreeMap<String, String>>,
    staff_parts: &mut BTreeMap<String, String>,
) -> Vec<Item> {
    let part = &b.parts[p];
    let mut nodes = Vec::new();
    let names = |with: &mut Vec<BlockItem>| {
        with.push(assign("instrumentName", quote(&part.display)));
        if !part.abbrev.is_empty() {
            with.push(assign("shortInstrumentName", quote(&part.abbrev)));
        }
    };
    let mut staves = Vec::new();
    for s in 1..=part.staves {
        let sts: &[StreamId] = &part.staff_streams[&s];
        let staff_name = b.streams[sts[0]].name.clone();
        staff_parts.insert(staff_name.clone(), part.pid.clone());
        let mut with = Vec::new();
        if part.staves == 1 {
            names(&mut with);
        }
        if !part.percussion {
            with.push(assign("midiInstrument", quote(&part.instrument)));
        }
        let vctx = if part.percussion {
            "DrumVoice"
        } else {
            "Voice"
        };
        // a drum staff's voices are in its first stream's bars
        let sts = if part.percussion { &sts[..1] } else { sts };
        let music = if let [st] = sts {
            let name = &b.streams[*st].name;
            if lyr_by_stream.get(name).is_some_and(|l| !l.is_empty()) {
                new_context(vctx, Some(name), reference(name))
            } else {
                reference(name)
            }
        } else {
            let items = sts
                .iter()
                .enumerate()
                .map(|(i, &st)| {
                    let name = &b.streams[st].name;
                    let voice = Item::Command(Command {
                        name: format!("voice{}", NUM_WORDS[(i + 1).min(4)]),
                    });
                    let seq = Item::Seq(Group {
                        items: vec![voice, reference(name)],
                    });
                    new_context(vctx, Some(name), seq)
                })
                .collect();
            Item::Sim(Group { items })
        };
        let staff_ctx = if part.percussion {
            "DrumStaff"
        } else {
            "Staff"
        };
        let mut node = new_context(staff_ctx, Some(&staff_name), music);
        if let Item::Context(c) = &mut node {
            c.with = (!with.is_empty()).then_some(with);
        }
        staves.push(node);
        for &st in sts {
            let stream = &b.streams[st];
            let mut verses: Vec<(&String, &String)> = stream.lyrics.iter().collect();
            verses.sort_by_cached_key(|(verse, _)| (int_or(Some(verse), 99), (*verse).clone()));
            for (_, var) in verses {
                let lyricsto = Item::Lyricsto(Lyricsto {
                    voice: stream.name.clone(),
                    music: Box::new(reference(var)),
                });
                staves.push(new_context("Lyrics", None, lyricsto));
            }
        }
    }
    if part.staves == 1 {
        nodes.extend(staves);
        return nodes;
    }
    let mut with = Vec::new();
    names(&mut with);
    let ctx = if part.percussion {
        "StaffGroup"
    } else {
        "PianoStaff"
    };
    let mut node = new_context(ctx, None, Item::Sim(Group { items: staves }));
    if let Item::Context(c) = &mut node {
        c.with = Some(with);
    }
    nodes.push(node);
    nodes
}
