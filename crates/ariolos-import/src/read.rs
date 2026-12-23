//! `read_musicxml`, the top level: container, reader, instrument choice, header, then
//! [`build_result`], the builder every front end shares: assembly, then print -> parse ->
//! print.

use std::collections::{BTreeMap, HashMap};

use ariolos_score::model::{Bar, Item, Score};
use ariolos_score::parser::MAX_SOURCE_BYTES;
use ariolos_score::{parse, print_score};

use crate::assemble::assemble;
use crate::builder::Builder;
use crate::catalogue;
use crate::container::load_score_element;
use crate::failure::{catch, FailureCode, ImportFailure};
use crate::reader::Reader;
use crate::report::Report;
use crate::result::{ImportResult, PartInfo, Stats};
use crate::source_notes::source_notes;
use crate::text::{clean_text, strip_space};
use crate::types::{Creator, Group, HeaderInfo, PartData};
use crate::xml::{Doc, El, ElId};
use crate::{Options, MAX_NOTES, MAX_PARTS, MAX_STAVES};

/// What [`build_result`] takes besides the parts, the report and the header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BuildOptions {
    /// `MusicXML` or `MIDI`, for the COMPOSITION NOTES style line.
    pub source_label: String,
    /// Whether a voice may move between two staves.
    pub staff_changes: bool,
}

/// Imports MusicXML bytes (.musicxml/.xml or a compressed .mxl) at sounding pitch.
pub fn read_musicxml(data: &[u8], opts: &Options) -> Result<ImportResult, ImportFailure> {
    catch(|| read_inner(data, opts))
}

/// The import itself; [`read_musicxml`] runs it under `failure::catch`.
fn read_inner(data: &[u8], opts: &Options) -> Result<ImportResult, ImportFailure> {
    let doc = load_score_element(data)?;
    let root = doc.el(doc.root());
    let mut rd = Reader::new(&doc, opts.instruments.clone());
    let (mut infos, order) = rd.read_part_list()?;
    // parts by id: a later duplicate id wins.
    let mut part_els: HashMap<Option<&str>, ElId> = HashMap::new();
    for p in root.findall("part") {
        part_els.insert(p.get("id"), p.id());
    }
    let mut parts = Vec::new();
    let mut els = Vec::new();
    for pid in &order {
        let Some(&el) = part_els.get(&Some(pid.as_str())) else {
            continue;
        };
        // the ids in `order` are unique, so each part is taken once.
        let Some(mut pd) = infos.remove(pid) else {
            continue;
        };
        if opts.track_names {
            if let Some((_, track)) = pd.name.split_once(", ") {
                pd.name = strip_space(track).to_string();
            }
        }
        parts.push(pd);
        els.push(el);
    }
    if parts.is_empty() {
        return Err(ImportFailure::new(FailureCode::Empty, "no parts"));
    }
    if parts.len() > MAX_PARTS {
        return Err(ImportFailure::new(FailureCode::TooLarge, "too many parts"));
    }
    for (pd, &el) in parts.iter_mut().zip(&els) {
        rd.read_part(pd, el)?;
    }
    let total_notes: usize = parts
        .iter()
        .map(|p| {
            p.measures
                .iter()
                .flat_map(|md| md.events.iter())
                .map(|&e| p.events[e].heads.len())
                .sum::<usize>()
        })
        .sum();
    if total_notes > MAX_NOTES {
        return Err(ImportFailure::new(FailureCode::TooLarge, "too many notes"));
    }
    if total_notes == 0 {
        return Err(ImportFailure::new(FailureCode::Empty, "no notes"));
    }
    // every staff number up to the highest one gets its own streams; without a cap
    // `<staff>10000</staff>` takes about 75 s of CPU
    let staff_beyond = |p: &PartData| {
        p.measures
            .iter()
            .flat_map(|md| md.events.iter())
            .any(|&e| p.events[e].staff > MAX_STAVES)
    };
    if parts.iter().any(staff_beyond) {
        return Err(ImportFailure::new(FailureCode::TooLarge, "too many staves"));
    }
    let suggest = |pd: &PartData| musicxml_suggestion(pd, opts.track_names);
    choose_instruments(&mut parts, &rd.overrides, &suggest);

    let report = std::mem::take(&mut rd.report);
    let groups = std::mem::take(&mut rd.groups);
    drop(rd);
    let header = header_info(doc.el(doc.root()), opts.default_title.as_deref());
    let build = BuildOptions {
        source_label: opts.source_label.clone(),
        staff_changes: true,
    };
    build_result(parts, groups, report, header, Some(doc), &build)
}

/// The builder on a front end's parts (`PartId` = position), from the measure grid to the
/// printed, parsed and printed again score. `doc` is the MusicXML document the parts' element
/// ids point into; a front end without one passes `None` and fills no `dirs`, `sounds` or
/// `barlines`. The document is dropped before the score is printed.
pub(crate) fn build_result(
    parts: Vec<PartData>,
    groups: Vec<Group>,
    report: Report,
    header: HeaderInfo,
    doc: Option<Doc>,
    opts: &BuildOptions,
) -> Result<ImportResult, ImportFailure> {
    let mut b = Builder::new(
        doc.as_ref(),
        report,
        parts,
        groups,
        opts.source_label.clone(),
    );
    b.staff_changes = opts.staff_changes;
    b.grid();
    // report codes collected while reading used measure indexes; map them to bar labels
    b.report = b.report.relabel(&b.labels);
    b.make_streams();
    // every stream prints every measure, so parts x staves x voices x measures can ask for
    // far more text (and memory) than the score parser reads back; refused before filling
    let bound = b.printed_lower_bound();
    if bound > MAX_SOURCE_BYTES {
        return Err(too_large_score());
    }
    b.fill_timelines();
    b.apply_attributes();
    b.apply_directions();
    b.resolve_spanners();
    b.repeat_plan();
    let lyric_vars = b.lyrics();

    let (model, staff_parts) = assemble(&mut b, lyric_vars, &header);
    // Notes strict notation cannot write (all shorter than a 128th) leave none written: the
    // import is as empty as a file of rests alone.
    if !writes_notes(&model) {
        return Err(ImportFailure::new(FailureCode::Empty, "no notes written"));
    }
    // the result's parts from the builder, so that builder and document are gone
    // before the score is printed, parsed and printed again (the peak of a large import)
    let source_notes = source_notes(&b);
    let parts_info = parts_info(&b);
    let stats = Stats {
        parts: b.parts.len(),
        bars: b.n,
        notes: parts_info.iter().map(|p| p.notes).sum(),
    };
    let report = b.report.as_list();
    let bar_starts = b
        .labels
        .iter()
        .cloned()
        .zip(b.starts.iter().copied())
        .collect();
    let title = header.title;
    drop(b);
    drop(doc);
    let text = printed(&model)?;
    drop(model);
    debug_assert!(bound <= text.len(), "{bound} > {}", text.len());
    if text.len() > MAX_SOURCE_BYTES {
        return Err(too_large_score());
    }
    let canon = parse(&text).map_err(|_| {
        ImportFailure::new(FailureCode::Internal, "the printed score does not parse")
    })?;
    drop(text);
    let text2 = printed(&canon)?;
    Ok(ImportResult {
        score: canon,
        text: text2,
        report,
        parts: parts_info,
        source_notes,
        staff_parts,
        bar_starts,
        title,
        stats,
    })
}

/// Whether a bar of `score` holds a note or chord.
fn writes_notes(score: &Score) -> bool {
    fn holds(items: &[Item]) -> bool {
        items.iter().any(|it| match it {
            Item::Note(_) | Item::Chord(_) => true,
            Item::Tuplet(t) => holds(&t.items),
            Item::Grace(g) => holds(&g.items),
            Item::Sim(g) | Item::Seq(g) => holds(&g.items),
            _ => false,
        })
    }
    score.measures.iter().any(|m| {
        m.bars.values().any(|bar| match bar {
            Bar::Structured(b) => holds(&b.items),
            Bar::TextOnly(_) => true,
        })
    })
}

/// The printed text of `score`.
fn printed(score: &Score) -> Result<String, ImportFailure> {
    print_score(score)
        .map_err(|_| ImportFailure::new(FailureCode::Internal, "the score could not be printed"))
}

/// A printed score longer than the score parser reads.
fn too_large_score() -> ImportFailure {
    ImportFailure::new(FailureCode::TooLarge, "the score is too large")
}

/// `el.findtext(tag)`, `""` without such a child.
fn findtext<'d>(el: El<'d>, tag: &str) -> &'d str {
    el.findtext(tag).unwrap_or("")
}

/// The title: work title, movement title, the first title credit,
/// the default title; `None` when all are empty.
fn find_title(root: El<'_>, default_title: Option<&str>) -> Option<String> {
    let mut title = String::new();
    if let Some(work) = root.find("work") {
        title = clean_text(findtext(work, "work-title"), 200);
    }
    if title.is_empty() {
        title = clean_text(findtext(root, "movement-title"), 200);
    }
    if title.is_empty() {
        for cr in root.findall("credit") {
            if strip_space(findtext(cr, "credit-type")) == "title" {
                title = clean_text(findtext(cr, "credit-words"), 200);
                break;
            }
        }
    }
    if title.is_empty() {
        title = clean_text(default_title.unwrap_or(""), 200);
    }
    (!title.is_empty()).then_some(title)
}

/// The header of a MusicXML score: [`find_title`], the first creator of each role in document
/// order (lyricist and poet both `poet`), the rights.
fn header_info(root: El<'_>, default_title: Option<&str>) -> HeaderInfo {
    let mut header = HeaderInfo {
        title: find_title(root, default_title),
        ..HeaderInfo::default()
    };
    if let Some(ident) = root.find("identification") {
        for cr in ident.findall("creator") {
            let role = match cr.get("type").unwrap_or("") {
                "composer" => Creator::Composer,
                "lyricist" | "poet" => Creator::Poet,
                "arranger" => Creator::Arranger,
                _ => continue,
            };
            let txt = clean_text(cr.text().unwrap_or(""), 100);
            if !txt.is_empty() && !header.creators.iter().any(|(c, _)| *c == role) {
                header.creators.push((role, txt));
            }
        }
        let rights = clean_text(findtext(ident, "rights"), 150);
        header.rights = (!rights.is_empty()).then_some(rights);
    }
    header
}

/// The MusicXML suggestion for a part: a MIDI track name states the instrument (the program
/// is a hint); in MusicXML the part's MIDI program is the explicit statement, then its
/// `<instrument-sound>`, the name only a fallback.
fn musicxml_suggestion(pd: &PartData, track_names: bool) -> &'static str {
    let suggested = catalogue::suggest(pd.program, &pd.name, pd.percussion, track_names);
    if pd.program.is_none() && !track_names && !pd.percussion {
        return catalogue::from_sound(&pd.sound).unwrap_or(suggested);
    }
    suggested
}

/// The instrument loop of `read_musicxml`, shared by the front ends: suggested (`suggest`,
/// a drum suggestion only for a percussion part), chosen (override or suggestion), display
/// name, abbreviation dropped for a changed instrument.
pub(crate) fn choose_instruments(
    parts: &mut [PartData],
    overrides: &BTreeMap<String, String>,
    suggest: &dyn Fn(&PartData) -> &'static str,
) {
    for pd in parts {
        let chosen = overrides.get(&pd.pid);
        let mut suggested = suggest(pd);
        if suggested == catalogue::DRUMS && !pd.percussion {
            suggested = "acoustic grand";
        }
        pd.suggested = suggested.to_string();
        pd.instrument = if pd.percussion {
            catalogue::DRUMS.to_string()
        } else {
            match chosen {
                Some(c) if !c.is_empty() && catalogue::program_of(c).is_some() => c.clone(),
                _ => suggested.to_string(),
            }
        };
        pd.display = if pd.instrument == suggested && !pd.name.is_empty() {
            pd.name.clone()
        } else {
            catalogue::label(&pd.instrument)
        };
        if pd.instrument != suggested {
            pd.abbrev.clear();
        }
    }
}

/// The parts' records and note counts after building (cue heads are cleared by then).
fn parts_info(b: &Builder<'_>) -> Vec<PartInfo> {
    b.parts
        .iter()
        .map(|p| {
            let notes = p
                .measures
                .iter()
                .flat_map(|md| md.events.iter())
                .map(|&e| &p.events[e])
                .filter(|ev| ev.grace.is_none())
                .map(|ev| ev.heads.len())
                .sum();
            PartInfo {
                id: p.pid.clone(),
                name: if p.name.is_empty() {
                    p.display.clone()
                } else {
                    p.name.clone()
                },
                instrument: p.instrument.clone(),
                suggested: p.suggested.clone(),
                program: p.program,
                percussion: p.percussion,
                staves: p.staves,
                notes,
                label: p.display.clone(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ariolos_score::model::{Base, BlockItem, Step};

    use crate::assemble::header_items;
    use crate::num::Q;
    use crate::pitch::Spelled;
    use crate::types::{Attr, AttrValue, Ev, EvKind, Head, MeasureData, Plain, TimeSig, Written};
    use crate::xml::parse_xml;

    fn part(pid: &str, name: &str, program: Option<u8>, sound: &str) -> PartData {
        let mut pd = PartData::new(pid.to_string());
        pd.name = name.to_string();
        pd.abbrev = "Ab.".to_string();
        pd.program = program;
        pd.sound = sound.to_string();
        pd
    }

    #[test]
    fn instruments_follow_program_sound_name_and_override() {
        let mut parts = vec![
            part("P1", "Clarinet in Bb", Some(71), ""),
            part("P2", "", None, "strings.cello"),
            part("P3", "Violin I", None, ""),
            part("P4", "Bass Drum", Some(0), ""),
            part("P5", "Flute", Some(73), ""),
            part("P6", "Oboe", Some(68), ""),
        ];
        parts[3].percussion = true;
        let overrides: BTreeMap<String, String> =
            [("P5", "flute"), ("P6", "kazoo"), ("P1", "violin")]
                .into_iter()
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect();
        choose_instruments(&mut parts, &overrides, &|pd| musicxml_suggestion(pd, false));
        let got: Vec<(&str, &str, &str, &str)> = parts
            .iter()
            .map(|p| {
                (
                    p.suggested.as_str(),
                    p.instrument.as_str(),
                    p.display.as_str(),
                    p.abbrev.as_str(),
                )
            })
            .collect();
        assert_eq!(
            got,
            [
                // an override changes instrument, display and drops the abbreviation
                ("clarinet", "violin", "Violin", ""),
                // no program: the sound names it; no name: the label
                ("cello", "cello", "Cello", "Ab."),
                ("violin", "violin", "Violin I", "Ab."),
                ("drums", "drums", "Bass Drum", "Ab."),
                ("flute", "flute", "Flute", "Ab."),
                // a name outside the catalogue is ignored
                ("oboe", "oboe", "Oboe", "Ab."),
            ]
        );
    }

    #[test]
    fn voice_numbers_that_never_meet_share_a_stream() {
        // four voice numbers of one staff
        use std::collections::BTreeSet;
        let occupied: BTreeMap<String, BTreeSet<usize>> =
            [("1", &[0, 1][..]), ("2", &[0]), ("3", &[1]), ("9", &[0, 1])]
                .into_iter()
                .map(|(v, ms)| (v.to_string(), ms.iter().copied().collect()))
                .collect();
        let weight = |v: &str| if v == "1" || v == "9" { 8 } else { 1 };
        assert_eq!(
            crate::builder::voice_groups(&occupied, weight),
            [vec!["1"], vec!["2", "3"], vec!["9"]]
        );
    }

    #[test]
    fn a_track_name_wins_over_the_program_in_midi_imports() {
        let mut parts = vec![
            part("P1", "Clarinet", Some(0), "strings.cello"),
            part("P2", "Snare Drum", Some(0), ""),
        ];
        choose_instruments(&mut parts, &BTreeMap::new(), &|pd| {
            musicxml_suggestion(pd, true)
        });
        assert_eq!(parts[0].suggested, "clarinet");
        // a drum name on a pitched part: the piano
        assert_eq!(parts[1].suggested, "acoustic grand");
        assert_eq!(parts[1].display, "Snare Drum");
    }

    fn title_and_header(
        xml: &str,
        default: Option<&str>,
    ) -> (Option<String>, Vec<(String, String)>) {
        let doc = parse_xml(xml).unwrap();
        let info = header_info(doc.el(doc.root()), default);
        let hdr = header_items(&info)
            .into_iter()
            .map(|it| match it {
                BlockItem::Assign(a) => (a.name, a.value),
                other => panic!("{other:?}"),
            })
            .collect();
        (info.title, hdr)
    }

    fn pairs(v: &[(&str, &str)]) -> Vec<(String, String)> {
        v.iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect()
    }

    #[test]
    fn titles_and_header_from_the_score() {
        // an empty work title falls through to the movement title, cleaned
        assert_eq!(
            title_and_header(
                "<s><work><work-title>  </work-title></work>\
                 <movement-title>M\u{200b}ove  \tment</movement-title></s>",
                None
            ),
            (
                Some("M ove ment".into()),
                pairs(&[("title", "\"M ove ment\""), ("tagline", "##f")])
            )
        );
        // the first credit typed title (stripped type), quoted
        assert_eq!(
            title_and_header(
                "<s><credit><credit-type>subtitle</credit-type><credit-words>No</credit-words>\
                 </credit><credit><credit-type> title </credit-type><credit-words>Cr \"q\"\
                 </credit-words></credit><credit><credit-type>title</credit-type>\
                 <credit-words>Second</credit-words></credit></s>",
                None
            ),
            (
                Some("Cr \"q\"".into()),
                pairs(&[("title", "\"Cr \\\"q\\\"\""), ("tagline", "##f")])
            )
        );
        // creators: the first of each role in document order, lyricist and poet both
        // `poet`; rights
        assert_eq!(
            title_and_header(
                "<s><identification><creator type=\"lyricist\">L</creator><creator \
                 type=\"poet\">P</creator><creator type=\"composer\"> </creator><creator \
                 type=\"composer\">C\\</creator><creator>X</creator><creator \
                 type=\"arranger\">A</creator><rights>(c) R</rights></identification></s>",
                Some("Stem")
            ),
            (
                Some("Stem".into()),
                pairs(&[
                    ("title", "\"Stem\""),
                    ("poet", "\"L\""),
                    ("composer", "\"C\\\\\""),
                    ("arranger", "\"A\""),
                    ("copyright", "\"(c) R\""),
                    ("tagline", "##f"),
                ])
            )
        );
        assert_eq!(
            title_and_header("<s/>", Some("")),
            (None, pairs(&[("tagline", "##f")]))
        );
    }

    /// A timed c'' of `dur` (written `base`, `dots`) in measure `mi` of `pd`.
    fn c2(pd: &mut PartData, mi: usize, onset: Q, dur: Q, base: u8, dots: u32) {
        let mut ev = Ev::new(EvKind::Note, 1, "1", mi, onset, dur);
        ev.heads.push(Head {
            pitch: Some(Spelled {
                step: Step::C,
                halves: 0,
                octave: 5,
            }),
            key: 72,
            ..Head::default()
        });
        ev.written = Some(Written {
            base: Base::Fraction(base),
            dots,
        });
        pd.events.push(ev);
        let md = &mut pd.measures[mi];
        md.events.push(pd.events.len() - 1);
        md.length = md.length.max(onset + dur);
    }

    /// Two bars of 6/8 as a front end without a document builds them, with `plain` items.
    fn plain_part(pid: &str, plain: [Vec<(Q, Plain)>; 2]) -> PartData {
        let mut pd = PartData::new(pid.to_string());
        let attr = |staff, value| Attr {
            pos: Q::ZERO,
            staff,
            value,
            transpose: None,
        };
        for (mi, items) in plain.into_iter().enumerate() {
            let mut md = MeasureData::new((mi + 1).to_string());
            md.plain = items;
            pd.measures.push(md);
        }
        pd.measures[0].attrs = vec![
            attr(
                None,
                AttrValue::Time(TimeSig {
                    total: Q::new(3, 4),
                    spec: Some((vec![6], 8)),
                    symbol: None,
                }),
            ),
            attr(
                Some(1),
                AttrValue::Key {
                    fifths: 0,
                    mode: "major".into(),
                },
            ),
            attr(
                Some(1),
                AttrValue::Clef {
                    sign: "G".into(),
                    line: Some(2),
                    octave_change: 0,
                },
            ),
        ];
        for mi in 0..2 {
            c2(&mut pd, mi, Q::ZERO, Q::new(3, 8), 4, 1);
            c2(&mut pd, mi, Q::new(3, 8), Q::new(3, 8), 4, 1);
        }
        pd
    }

    #[test]
    fn plain_items_reach_the_score_without_a_document() {
        let tempo = Plain::Tempo {
            unit: (Q::new(1, 4), 1),
            per_minute: 56,
            text: Some("Andante".into()),
        };
        let words = |text: &str| Plain::Words {
            staff: 1,
            text: text.into(),
        };
        let mut parts = vec![
            plain_part(
                "P1",
                [
                    vec![(Q::ZERO, tempo), (Q::new(3, 8), words("dolce"))],
                    vec![(Q::ZERO, Plain::Mark("A".into()))],
                ],
            ),
            // the same mark at the same position prints once; a second tempo there of
            // another speed neither, and the report says so
            plain_part(
                "P2",
                [
                    vec![(
                        Q::ZERO,
                        Plain::Tempo {
                            unit: (Q::new(1, 2), 0),
                            per_minute: 30,
                            text: None,
                        },
                    )],
                    vec![
                        (Q::ZERO, Plain::Mark("A".into())),
                        (Q::new(3, 8), words("")),
                    ],
                ],
            ),
        ];
        let suggest = |pd: &PartData| if pd.pid == "P1" { "flute" } else { "oboe" };
        let overrides = BTreeMap::from([("P2".to_string(), "clarinet".to_string())]);
        choose_instruments(&mut parts, &overrides, &suggest);
        let header = HeaderInfo {
            title: Some("Plain".into()),
            creators: vec![(Creator::Composer, "C".into())],
            rights: Some("R".into()),
        };
        let opts = BuildOptions {
            source_label: "MIDI".into(),
            staff_changes: false,
        };
        let res = build_result(parts, Vec::new(), Report::new(), header, None, &opts)
            .expect("the parts build");
        // the printed lines with the column alignment collapsed
        let lines: Vec<String> = res
            .text
            .lines()
            .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
            .collect();
        let has = |want: &str| lines.iter().any(|l| l == want);
        assert!(has("% Style: Imported from MIDI"), "{}", res.text);
        assert!(has("% Tempo: Andante 4. = 56"), "{}", res.text);
        assert!(has("% Instruments: Flute, Clarinet"), "{}", res.text);
        assert!(has("title = \"Plain\""), "{}", res.text);
        assert!(has("composer = \"C\""), "{}", res.text);
        assert!(has("copyright = \"R\""), "{}", res.text);
        // a dotted-quarter tempo with its text, words on the note sounding at 3/8, the mark
        // in the first stream
        assert!(
            has(concat!(
                "flute.1 = { \\clef treble \\key c \\major \\time 6/8 ",
                "\\tempo \"Andante\" 4. = 56 c''4. c''4.-\"dolce\" }"
            )),
            "{}",
            res.text
        );
        assert!(
            has("flute.2 = { \\sectionLabel \"A\" c''4. c''4. }"),
            "{}",
            res.text
        );
        assert!(
            has("clarinet.1 = { \\clef treble \\key c \\major \\time 6/8 c''4. c''4. }"),
            "{}",
            res.text
        );
        assert!(has("clarinet.2 = { c''4. c''4. }"), "{}", res.text);
        assert_eq!(res.text.matches("\\tempo").count(), 1, "{}", res.text);
        assert_eq!(res.title.as_deref(), Some("Plain"));
        let ids: Vec<(&str, &str, &str)> = res
            .parts
            .iter()
            .map(|p| (p.id.as_str(), p.instrument.as_str(), p.suggested.as_str()))
            .collect();
        assert_eq!(ids, [("P1", "flute", "flute"), ("P2", "clarinet", "oboe")]);
        assert_eq!(res.stats.notes, 8);
        let report: Vec<(&str, Vec<String>)> = res
            .report
            .iter()
            .map(|e| (e.code.as_str(), e.details.clone()))
            .collect();
        assert_eq!(report, [("other", vec!["tempo".to_string()])]);
    }
}
