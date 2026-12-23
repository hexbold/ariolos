//! The replies of `ariolos score parse --slices` and `--parts`, JSON on stdout. They read the
//! score with ariolos-score's parser, the lexer and ariolos-musicxml's interpretation, never
//! LilyPond. Text comes back as the source has it; escaping it for display is the caller's.
//!
//! `--slices`: `{"sliceable": true, "slices": [{"stream", "label", "bar", "start", "end"}],
//! "free_text": [...]}` with byte offsets, or `{"sliceable": false, "reason", "free_text"}`.
//! `--parts`: `{"readable": true, "parts": [{"name", "short_name", "instrument", "percussion",
//! "staves", "streams", "stream_staves"}]}`, or `{"readable": false, "reason"}`; `stream_staves`
//! gives each stream's 1-based staff in its part. `free_text` lists the text a score carries
//! besides its music: `{"kind", "field", "line", "start", "end", "text"}` for each comment,
//! header field, markup, lyric block, part name and displayed string (a tempo, mark or text
//! script).

use std::collections::{BTreeMap, HashMap};
use std::ops::Range;

use ariolos_lex::{Kind, Token};
use ariolos_score::parser::{parse_detailed, unquote};
use serde_json::{json, Value};

use super::slices::{closes, name_start, opens, slices};

/// One piece of free text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FreeText {
    pub kind: &'static str,
    /// The header field (`title`), for kind `header`.
    pub field: Option<String>,
    pub line: usize,
    pub bytes: Range<usize>,
    pub text: String,
}

/// `score parse --slices`.
pub fn slices_reply(source: &str) -> Value {
    let free = free_text_json(source, &ariolos_lex::tokenize(source));
    match slices(source) {
        Ok(found) => {
            let slices: Vec<Value> = found
                .iter()
                .map(|s| {
                    json!({"stream": s.stream, "label": s.label, "bar": s.bar,
                        "start": s.bytes.start, "end": s.bytes.end})
                })
                .collect();
            json!({"sliceable": true, "slices": slices, "free_text": free})
        }
        Err(reason) => json!({"sliceable": false, "reason": reason.code(), "free_text": free}),
    }
}

/// `score parse --parts`: the parts as the MusicXML export interprets the score, each with the
/// streams its notes are written in and the staff of each (its first note's), from the source
/// map of the score parser's model. `streams` and `stream_staves` are null where the map names
/// none: the score parser or the export refuses the score, or the interpretation keeps no
/// source offset for the part's notes (drum notes).
pub fn parts_reply(source: &str) -> Value {
    // Two independent readings of the text. The helper gets as much stack as the main thread
    // has; where none can be started, this thread does both.
    let (interpreted, found) = std::thread::scope(|scope| {
        let helper = std::thread::Builder::new()
            .stack_size(8 * 1024 * 1024)
            .spawn_scoped(scope, || part_streams(source));
        let interpreted = ariolos_musicxml::interpret_source(source);
        let found = match helper {
            Ok(helper) => helper.join().unwrap_or_default(),
            Err(_) => part_streams(source),
        };
        (interpreted, found)
    });
    let interpreted = match interpreted {
        Ok(interpreted) => interpreted,
        Err(ariolos_musicxml::SourceError::Unsupported(refused)) => {
            return json!({"readable": false, "reason": refused.to_string()});
        }
        Err(_) => return json!({"readable": false, "reason": "export"}),
    };
    let order = &interpreted.score.streams;
    let mut streams = found;
    for list in &mut streams {
        list.sort_by_key(|(stream, _)| order.iter().position(|s| s == stream));
    }
    let parts: Vec<Value> = (interpreted.timeline.parts.iter().enumerate())
        .map(|(index, part)| {
            let found = streams.get(index).filter(|found| !found.is_empty());
            let names = found.map(|found| found.iter().map(|(s, _)| s).collect::<Vec<_>>());
            let staves = found.map(|found| found.iter().cloned().collect::<BTreeMap<_, _>>());
            json!({"name": part.name, "short_name": part.abbr, "instrument": part.midi,
                "percussion": part.drum, "staves": part.staves.len(), "streams": names,
                "stream_staves": staves})
        })
        .collect();
    json!({"readable": true, "parts": parts})
}

/// Per part index, the streams of its events with the staff of each stream's first event: the
/// source map's event spans start at the head offsets the parser lists, whose pointers name the
/// bar's stream.
fn part_streams(source: &str) -> Vec<Vec<(String, u64)>> {
    let Ok(parsed) = parse_detailed(source) else {
        return Vec::new();
    };
    let anchors: HashMap<String, usize> = parsed.positions.iter().cloned().collect();
    let mut stream_at: HashMap<usize, &str> = HashMap::new();
    for (pointer, at) in &parsed.positions {
        let mut parts = pointer.split('/');
        if let (Some(""), Some("measures"), Some(_), Some("bars"), Some(stream)) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) {
            stream_at.insert(*at, stream);
        }
    }
    let map = ariolos_musicxml::Source {
        text: source,
        anchors: &anchors,
    };
    let Ok(map) = ariolos_musicxml::source_map(&parsed.score, &map) else {
        return Vec::new();
    };
    let mut streams: Vec<Vec<(String, u64)>> = Vec::new();
    for event in map["events"].as_array().into_iter().flatten() {
        let (Some(part), Some(at), Some(staff)) = (
            event["part"].as_u64(),
            event["span"][0].as_u64(),
            event["staff"].as_u64(),
        ) else {
            continue;
        };
        let (Ok(part), Ok(at)) = (usize::try_from(part), usize::try_from(at)) else {
            continue;
        };
        let Some(stream) = stream_at.get(&at) else {
            continue;
        };
        if streams.len() <= part {
            streams.resize(part + 1, Vec::new());
        }
        if !streams[part].iter().any(|(s, _)| s == stream) {
            streams[part].push(((*stream).to_owned(), staff));
        }
    }
    streams
}

fn free_text_json(source: &str, tokens: &[Token]) -> Vec<Value> {
    let entries = free_text(source, tokens);
    let entry = |e: FreeText| {
        json!({"kind": e.kind, "field": e.field, "line": e.line,
            "start": e.bytes.start, "end": e.bytes.end, "text": e.text})
    };
    entries.into_iter().map(entry).collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Block {
    Header,
    Lyrics(usize),
    Other,
}

/// The free text of `source` in source order (`tokens` are its tokens).
pub fn free_text(source: &str, tokens: &[Token]) -> Vec<FreeText> {
    let lines = Lines::new(source);
    let mut out = Vec::new();
    let mut stack: Vec<Block> = Vec::new();
    // The lyric blocks open on `stack`, and for each code token the first of its glued run
    // (`upper` `.` `1`): counted as they come, so deep nesting and long runs stay linear.
    let mut lyrics = 0usize;
    let mut code: Vec<&Token> = Vec::new();
    let mut runs: Vec<usize> = Vec::new();
    let mut push =
        |kind: &'static str, field: Option<String>, bytes: Range<usize>, text: String| {
            let line = lines.line(bytes.start);
            out.push(FreeText {
                kind,
                field,
                line,
                bytes,
                text,
            });
        };
    for token in tokens {
        if token.kind.is_comment() {
            let body = token.text.trim_start_matches('%');
            let body = body
                .strip_prefix('{')
                .map_or(body, |b| b.strip_suffix("%}").unwrap_or(b));
            push(
                "comment",
                None,
                token.byte..token.byte_end(),
                body.trim().to_owned(),
            );
            continue;
        }
        let in_lyrics = lyrics > 0;
        if opens(token.kind) {
            let block = match code.last().map(|t| t.text.as_str()) {
                Some("\\header") => Block::Header,
                Some("\\lyricmode" | "\\addlyrics" | "\\lyrics") => Block::Lyrics(token.byte),
                _ if lyricsto(&code) => Block::Lyrics(token.byte),
                _ => Block::Other,
            };
            lyrics += usize::from(matches!(block, Block::Lyrics(_)));
            stack.push(block);
        } else if closes(token.kind) {
            if let Some(Block::Lyrics(start)) = stack.pop() {
                lyrics -= 1;
                if lyrics == 0 {
                    // The opener is ASCII, so its first character ends one byte on.
                    let words: Vec<&str> =
                        source[start + 1..token.byte].split_whitespace().collect();
                    push("lyrics", None, start..token.byte_end(), words.join(" "));
                }
            }
        } else if !in_lyrics && matches!(token.kind, Kind::String | Kind::Markup) {
            let header = stack.last() == Some(&Block::Header);
            let named = assigned(&code, &runs);
            let text = match token.kind {
                Kind::String => unquote(&token.text),
                _ => ariolos_lex::folded(token).into_owned(),
            };
            let shown = matches!(
                code.last().map(|t| t.text.as_str()),
                Some("\\tempo" | "\\mark" | "^" | "_" | "-")
            );
            let bytes = token.byte..token.byte_end();
            match named.as_deref() {
                Some(field) if header => push("header", Some(field.to_owned()), bytes, text),
                Some(name) if name.ends_with("nstrumentName") => {
                    push("part_name", None, bytes, text)
                }
                _ if token.kind == Kind::Markup => push("markup", None, bytes, text),
                _ if shown => push("text", None, bytes, text),
                _ => {}
            }
        }
        let run = match runs.last() {
            Some(&first) if !token.space => first,
            _ => code.len(),
        };
        runs.push(run);
        code.push(token);
    }
    out
}

/// `\lyricsto "voice"` right before the brace.
fn lyricsto(code: &[&Token]) -> bool {
    matches!(code, [.., to, name] if to.text == "\\lyricsto" && name.kind == Kind::String)
}

/// The name of an assignment `name = ` that ends right before the next token (`runs`: the first
/// token of each token's glued run).
fn assigned(code: &[&Token], runs: &[usize]) -> Option<String> {
    let [.., equals] = code else {
        return None;
    };
    if equals.kind != Kind::Equals || code.len() < 2 {
        return None;
    }
    let first = name_start(runs, code.len() - 2);
    let name: String = code[first..code.len() - 1]
        .iter()
        .map(|t| t.text.as_str())
        .collect();
    Some(name.trim_matches('"').to_owned())
}

/// 1-based line numbers of byte offsets.
struct Lines(Vec<usize>);

impl Lines {
    fn new(source: &str) -> Self {
        let starts = std::iter::once(0).chain(source.match_indices('\n').map(|(at, _)| at + 1));
        Self(starts.collect())
    }

    fn line(&self, at: usize) -> usize {
        self.0.partition_point(|start| *start <= at)
    }
}

#[cfg(test)]
#[path = "reads/tests.rs"]
mod tests;
