//! Parser behaviour that the recorded fixtures do not cover: refusal categories, the parser's
//! bounds and the head-token offsets. The recorded results are checked in `fixtures.rs`.

use ariolos_score::model::{Bar, Item, Score, Top};
use ariolos_score::parser::{MAX_DEPTH, MAX_SOURCE_BYTES};
use ariolos_score::{parse, parse_detailed, print_score, Category};

const HEAD: &str = "\\language \"english\"\n";

fn category(source: &str) -> Category {
    parse(source).expect_err("refused").category()
}

#[test]
fn refusals_have_stable_categories() {
    let cases = [
        ("\\language \"deutsch\"\n", Category::Language, "language"),
        ("rh.1 = { c4 }\n", Category::NoLanguage, "no_language"),
        (
            "\\language \"english\"\nrh.1 = { c4 }\nrh.1 = { d4 }\n",
            Category::DuplicateBar,
            "duplicate_bar",
        ),
        (
            "\\language \"english\"\nx = { c4 >> }\n",
            Category::Unbalanced,
            "unbalanced",
        ),
        (
            "\\language \"english\"\nx = { c4 <c e\n",
            Category::Unterminated,
            "unterminated",
        ),
        (
            "\\language \"english\"\n\\version",
            Category::Malformed,
            "malformed",
        ),
        (
            "\\language \"english\"\n\\header x\n",
            Category::Malformed,
            "malformed",
        ),
        (
            "\\language \"english\"\nrh.1 = { c4-| }\n",
            Category::Malformed,
            "malformed",
        ),
        (
            "\\language \"english\"\nrh.1 = { c256 }\n",
            Category::Unrepresentable,
            "unrepresentable",
        ),
        (
            "\\language \"english\"\nrh.1 = { c4*0 }\n",
            Category::Unrepresentable,
            "unrepresentable",
        ),
        (
            "\\language \"english\"\nrh.1 = { c4*1/0*2 }\n",
            Category::Malformed,
            "malformed",
        ),
    ];
    for (source, want, code) in cases {
        assert_eq!(category(source), want, "{source:?}");
        assert_eq!(want.code(), code);
        assert_eq!(
            parse(source).unwrap_err().to_string(),
            format!("unsupported:{code}")
        );
    }
}

#[test]
fn values_outside_the_model_only_count_when_they_stay_in_it() {
    // The level-3 bar drops its events: the 256th note never enters the model.
    let source = format!("{HEAD}rh.1 = {{ c256 \\new Voice {{ c4 }} }}\nrh.2 = {{ 4 }}\n");
    let score = parse(&source).expect("parsed");
    assert!(
        matches!(&score.measures[0].bars["rh"], Bar::TextOnly(b) if b.reason == "\\new inside a bar")
    );
    // The verbatim bar still sets the inherited duration, which the next bar repeats.
    assert_eq!(
        category(&format!(
            "{HEAD}rh.1 = {{ \\new Voice {{ c4 }} c256 }}\nrh.2 = {{ c }}\n"
        )),
        Category::Unrepresentable
    );
    // A discarded free-context attempt does not count either.
    let free = format!("{HEAD}x = {{ \\tuplet 3/2 4*0 c }}\n");
    let score = parse(&free).expect("parsed");
    assert!(matches!(&score.head[0], Top::Assign(_)));
}

#[test]
fn bounds_refuse_without_failing() {
    let deep = format!(
        "{HEAD}x = {}{}\n",
        "{ ".repeat(MAX_DEPTH + 5),
        "} ".repeat(MAX_DEPTH + 5)
    );
    assert_eq!(category(&deep), Category::TooDeep);
    let shallow = format!(
        "{HEAD}x = {}c4{}\n",
        "{ ".repeat(MAX_DEPTH - 5),
        " }".repeat(MAX_DEPTH - 5)
    );
    assert!(parse(&shallow).is_ok());
    let chain = format!(
        "{HEAD}rh.1 = {{ c4{} }}\n",
        "\\parenthesize ".repeat(2 * MAX_DEPTH)
    );
    assert_eq!(category(&chain), Category::TooDeep);
    let large = format!("{HEAD}{}", "%".repeat(MAX_SOURCE_BYTES));
    assert_eq!(category(&large), Category::TooLarge);
}

#[test]
fn deepest_accepted_nesting_fits_a_small_stack() {
    // Test threads have 2 MiB; the parser must not need more at the depth limit, also unoptimized.
    let source = format!(
        "{HEAD}x = {}c4 <c e>8-\\tweak color #red ^\\parenthesize \\p{}\n",
        "\\new Voice { << \\tuplet 3/2 { ".repeat(MAX_DEPTH / 5),
        " } >> }".repeat(MAX_DEPTH / 5)
    );
    let handle = std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(move || parse(&source).map(|_| ()))
        .unwrap();
    assert!(handle.join().expect("no stack overflow").is_ok());
}

#[test]
fn head_token_offsets_point_at_model_events() {
    let source = format!(
        "{HEAD}rh.1 = {{ c'4 <c e>4 q r8 \\skip 8 8 R1 }}\n\\score {{ {{ \\afterGrace c'2 {{ d16 }} }} }}\n"
    );
    let parsed = parse_detailed(&source).expect("parsed");
    let at = |offset: usize| source.chars().skip(offset).take(3).collect::<String>();
    let positions: Vec<(String, String)> = parsed
        .positions
        .iter()
        .map(|(ptr, offset)| (ptr.clone(), at(*offset)))
        .collect();
    let want = [
        ("/measures/0/bars/rh/items/0", "c'4"),
        ("/measures/0/bars/rh/items/1", "c e"),
        ("/measures/0/bars/rh/items/1/notes/0", "c e"),
        ("/measures/0/bars/rh/items/1/notes/1", "e>4"),
        ("/measures/0/bars/rh/items/3", "r8 "),
        ("/measures/0/bars/rh/items/6", "R1 "),
        ("/tail/0/items/0/items/0/items/0", "d16"),
        ("/tail/0/items/0/items/0/main", "c'2"),
    ];
    let want: Vec<(String, String)> = want
        .iter()
        .map(|(p, t)| (p.to_string(), t.to_string()))
        .collect();
    assert_eq!(positions, want);
    let rules: Vec<&str> = parsed.findings.iter().map(|f| f.rule).collect();
    assert_eq!(rules, ["L1.q", "L1.duration", "L1.syntax", "L1.syntax"]);
    assert_eq!(parsed.score_end, Some(source.chars().count() - 2));
    let Bar::Structured(bar) = &parsed.score.measures[0].bars["rh"] else {
        panic!("structured bar")
    };
    let Item::Chord(q) = &bar.items[2] else {
        panic!("q is a chord")
    };
    assert_eq!(q.notes.len(), 2);
}

#[test]
fn printed_models_parse_back_to_themselves() {
    let source = format!(
        "\\version \"2.24.0\"\n{HEAD}% head\nrh.1 = {{ cis'4 d'8. e'16 <c' e' g'>4-. q }} % one\nrh.2 = {{ \\tuplet 3/2 {{ c'8 d' e' }} r2 }}\n"
    );
    let score = parse(&source).expect("parsed");
    let printed = print_score(&score).expect("printed");
    let again = parse(&printed).expect("printed text parses");
    assert_eq!(again, score);
    assert_eq!(print_score(&again).unwrap(), printed);
}

#[test]
fn file_head_comments_stay_in_the_head() {
    fn head_comments(score: &Score) -> Vec<&str> {
        let texts = score.head.iter().filter_map(|t| match t {
            Top::Comment(c) => Some(c.text.as_str()),
            _ => None,
        });
        texts.collect()
    }
    fn round_trip(score: &Score) -> String {
        let printed = print_score(score).expect("printed");
        let again = parse(&printed).expect("printed text parses");
        assert_eq!(&again, score);
        assert_eq!(print_score(&again).unwrap(), printed);
        printed
    }

    // Comments before the last blank line stay in the head; the run directly above the first
    // bar variable is the first measure's. Later measures keep theirs, blank line or not.
    let source = format!(
        "{HEAD}\\header {{ tagline = ##f }}\n\n% NOTES\n% form\n\n% plan\n\n% === BAR 1 ===\nrh.1 = {{ c'1 }}\n\n% === BAR 2 ===\nrh.2 = {{ d'1 }}\n"
    );
    let score = parse(&source).expect("parsed");
    assert_eq!(head_comments(&score), [" NOTES", " form", " plan"]);
    assert_eq!(score.measures[0].bars["rh"].comments(), [" === BAR 1 ==="]);
    assert_eq!(score.measures[1].bars["rh"].comments(), [" === BAR 2 ==="]);
    let printed = round_trip(&score);
    assert!(
        printed.contains("% NOTES\n% form\n\n% plan\n\n% === BAR 1 ===\nrh.1 = "),
        "{printed}"
    );

    // No blank line: the whole run belongs to the first measure.
    let score = parse(&format!(
        "{HEAD}% NOTES\n% === BAR 1 ===\nrh.1 = {{ c'1 }}\n"
    ))
    .unwrap();
    assert!(head_comments(&score).is_empty());
    assert_eq!(
        score.measures[0].bars["rh"].comments(),
        [" NOTES", " === BAR 1 ==="]
    );
    round_trip(&score);

    // A blank line directly above the first bar variable: the whole run stays in the head.
    let score = parse(&format!("{HEAD}% NOTES\n% plan\n\nrh.1 = {{ c'1 }}\n")).unwrap();
    assert_eq!(head_comments(&score), [" NOTES", " plan"]);
    assert!(score.measures[0].bars["rh"].comments().is_empty());
    assert!(round_trip(&score).contains("% NOTES\n% plan\n\nrh.1 = "));
}

#[test]
fn blank_lines_after_top_level_comments_stay() {
    let source = format!(
        "{HEAD}% NOTES\n\n% plan\n\\header {{ }}\n% above rh.1\n\n% === BAR 1 ===\nrh.1 = {{ c'1 }}\n\nrhMusic = {{ \\rh.1 | }}\n% one\n\n% two\n\\score {{ \\rhMusic }}\n% end\n"
    );
    let score = parse(&source).expect("parsed");
    let blank: Vec<(&str, bool)> = score
        .head
        .iter()
        .chain(&score.tail)
        .filter_map(|t| match t {
            Top::Comment(c) => Some((c.text.as_str(), c.blank_after.is_some())),
            _ => None,
        })
        .collect();
    assert_eq!(
        blank,
        [
            (" NOTES", true),
            (" plan", false),
            (" above rh.1", true),
            (" one", true),
            (" two", false),
            (" end", false)
        ]
    );
    // A comment that becomes the bar's own ignores the blank line before it.
    assert_eq!(score.measures[0].bars["rh"].comments(), [" === BAR 1 ==="]);
    let printed = print_score(&score).expect("printed");
    assert!(printed.contains("% NOTES\n\n% plan\n\\header"), "{printed}");
    assert!(printed.contains("% one\n\n% two\n\\score"), "{printed}");
    // Only blank lines are added: every comment line is printed once.
    for line in source.lines().filter(|l| l.starts_with('%')) {
        assert_eq!(printed.lines().filter(|p| p == &line).count(), 1, "{line}");
    }
    let again = parse(&printed).expect("printed text parses");
    assert_eq!(again, score);
    assert_eq!(print_score(&again).unwrap(), printed);
}

#[test]
fn finger_functions_are_post_events_in_bars() {
    use ariolos_score::model::Post;
    fn verbatim_posts(items: &[Item]) -> Vec<Vec<String>> {
        items
            .iter()
            .filter_map(|item| match item {
                Item::Note(n) => n.post.as_ref(),
                Item::Chord(c) => c.post.as_ref(),
                _ => None,
            })
            .map(|post| {
                post.iter()
                    .map(|p| match p {
                        Post::Verbatim { lily } => lily.clone(),
                        Post::Tie { .. } => "~".to_string(),
                        other => format!("{other:?}"),
                    })
                    .collect()
            })
            .collect()
    }
    let source = format!(
        "{HEAD}rh.1 = {{ c''8\\finger \"4-5\"~ c''4. d''4^\\finger \"3\" <c'' e''>4\\rightHandFinger #2 }}\nrh.2 = {{ \\finger \"3\" g''1 }}\n"
    );
    let score = parse(&source).expect("parsed");
    let Bar::Structured(bar) = &score.measures[0].bars["rh"] else {
        panic!("structured bar: {:?}", score.measures[0].bars["rh"])
    };
    assert_eq!(
        verbatim_posts(&bar.items),
        [
            vec!["\\finger \"4-5\"", "~"],
            vec!["^\\finger \"3\""],
            vec!["\\rightHandFinger #2"]
        ]
    );
    // With no event before it, the function stays its own item.
    let Bar::Structured(bar) = &score.measures[1].bars["rh"] else {
        panic!("structured bar")
    };
    assert!(
        matches!(&bar.items[0], Item::Verbatim(v) if v.kind == "command:finger"),
        "{:?}",
        bar.items[0]
    );
    let printed = print_score(&score).expect("printed");
    assert!(
        printed.contains("c''8\\finger \"4-5\" ~ c''4."),
        "{printed}"
    );
    let again = parse(&printed).expect("printed text parses");
    assert_eq!(again, score);
}

#[test]
fn export_parse_reports_post_events_moved_onto_the_next_event() {
    use ariolos_score::parse_export;
    fn late(source: &str) -> Vec<String> {
        let parsed = parse_export(source).expect("parsed");
        let found = parsed.parsed.findings.iter();
        let found = found.filter(|f| f.rule == "L1.late_post");
        found.map(|f| f.location.clone()).collect()
    }
    // `a'2( | )a'2`: the `)` after the bar check goes onto the next note.
    assert_eq!(
        late(&format!("{HEAD}upper = {{ g'2 a'2( | )a'2 b'2 | }}\n")),
        ["upper"]
    );
    // At the start of a sequence, and once per move.
    assert_eq!(
        late(&format!(
            "{HEAD}m = {{ c'1( | {{ )d'1 }} \\clef bass ~ e1 }}\n"
        )),
        ["m", "m"]
    );
    // At the end of a sequence they go to the event after it (`{ a2 a2 | \ff } c1`).
    assert_eq!(
        late(&format!("{HEAD}m = {{ {{ c'1 | ( }} d'1) }}\n")),
        ["m"]
    );
    // A bar that starts with one is text-only: the model keeps its text, nothing is moved
    // there (the export reading of its music reports no findings).
    assert!(late(&format!(
        "{HEAD}rh.1 = {{ g'2 a'2( }}\nrh.2 = {{ )a'2 b'2 }}\n"
    ))
    .is_empty());
    // Post-events written on their event, also after a space, are not moved.
    assert!(late(&format!("{HEAD}m = {{ c'2( d'2) | e'2 ~ e'2 | }}\n")).is_empty());
    // The editor's parse has no such reading.
    let editor =
        parse_detailed(&format!("{HEAD}upper = {{ g'2 a'2( | )a'2 b'2 | }}\n")).expect("parsed");
    assert!(editor.findings.iter().all(|f| f.rule != "L1.late_post"));
}

/// The events of `items` in order, through nested music, each with its post-events (`ff`,
/// `accent`, `(` ...).
fn event_posts(items: &[Item], out: &mut Vec<Vec<String>>) {
    use ariolos_score::model::{Post, SlurSide};
    let names = |post: &Option<Vec<Post>>| -> Vec<String> {
        post.iter()
            .flatten()
            .map(|p| match p {
                Post::Dynamic { value, .. } => value.clone(),
                Post::Articulation { name, .. } | Post::Command { name, .. } => name.clone(),
                Post::Slur {
                    value: SlurSide::Open,
                    ..
                } => "(".to_string(),
                Post::Slur {
                    value: SlurSide::Close,
                    ..
                } => ")".to_string(),
                other => format!("{other:?}"),
            })
            .collect()
    };
    for item in items {
        match item {
            Item::Note(n) => out.push(names(&n.post)),
            Item::Chord(c) => out.push(names(&c.post)),
            Item::Rest(r) => out.push(names(&r.post)),
            Item::Seq(g) | Item::Sim(g) => event_posts(&g.items, out),
            Item::Grace(g) => event_posts(&g.items, out),
            Item::Tuplet(t) => {
                assert!(t.post.is_none(), "post-events on the tuplet: {:?}", t.post);
                event_posts(&t.items, out);
            }
            Item::AfterGrace(a) => {
                event_posts(std::slice::from_ref(&a.main), out);
                event_posts(&a.items, out);
            }
            Item::Repeat(r) => event_posts(std::slice::from_ref(&r.music), out),
            _ => {}
        }
    }
}

/// The export reading of `m = { <music> }`: the post-events of its events and the rules of
/// the findings about standalone post-events.
fn standalone(music: &str) -> (Vec<Vec<String>>, Vec<&'static str>) {
    use ariolos_score::model::Top;
    let parsed = ariolos_score::parse_export(&format!("{HEAD}m = {{ {music} }}\n"))
        .expect("parsed")
        .parsed;
    let Some(Top::Assign(m)) = parsed
        .score
        .head
        .iter()
        .find(|t| matches!(t, Top::Assign(_)))
    else {
        panic!("no assignment: {:?}", parsed.score.head)
    };
    let mut out = Vec::new();
    event_posts(std::slice::from_ref(&m.value), &mut out);
    let rules = parsed
        .findings
        .iter()
        .map(|f| f.rule)
        .filter(|r| r.ends_with("_post"))
        .collect();
    (out, rules)
}

#[test]
fn export_parse_places_standalone_post_events_where_lilypond_engraves_them() {
    // Checked with LilyPond 2.26 (MIDI velocities and the engraving): a standalone
    // post-event goes onto the event that starts where it stands, inside nested music too.
    let ff = || vec!["ff".to_string()];
    let none = Vec::<String>::new;
    let late = vec!["L1.late_post"];
    // Into `{ }`, a grace group (braced or not), a tuplet (its first note: written after the
    // tuplet a post-event is on its last) and the main note of `\afterGrace`.
    assert_eq!(
        standalone("g'4 | \\ff { c''2 } a'2"),
        (vec![none(), ff(), none()], late.clone())
    );
    assert_eq!(
        standalone("g'4 | \\ff \\grace { d''16 } c''2"),
        (vec![none(), ff(), none()], late.clone())
    );
    assert_eq!(
        standalone("g'4 | -> \\acciaccatura d''8 c''2"),
        (
            vec![none(), vec!["accent".to_string()], none()],
            late.clone()
        )
    );
    assert_eq!(
        standalone("g'4 | \\ff \\tuplet 3/2 { c''8 d'' e'' } f''4"),
        (vec![none(), ff(), none(), none(), none()], late.clone())
    );
    assert_eq!(
        standalone("g'4 | \\ff \\afterGrace c''2 { d''16 } a'2"),
        (vec![none(), ff(), none(), none()], late.clone())
    );
    // Past items that take no time, also inside the nested music.
    assert_eq!(
        standalone("g'4 | \\ff \\clef bass \\override NoteHead.color = #red { \\time 2/4 c2 } a2"),
        (vec![none(), ff(), none()], late.clone())
    );
    // From the end of nested music on to the event after it.
    assert_eq!(
        standalone("{ a'2 a'2 | \\ff } c''1"),
        (vec![none(), none(), ff()], late.clone())
    );
    assert_eq!(
        standalone("\\tuplet 3/2 { c''8 d'' e'' \\clef treble \\ff } f''4"),
        (vec![none(), none(), none(), ff()], late.clone())
    );
    // At the end of the music LilyPond engraves them on nothing: dropped, and a finding.
    assert_eq!(
        standalone("a'2 a'2 | c''1 | \\fermata \\bar \"|.\""),
        (vec![none(), none(), none()], vec!["L1.unattached_post"])
    );
    // A part of `<< >>` ends its music too.
    assert_eq!(
        standalone("<< { c''2 | \\ff } \\\\ { a'2 } >> a'2"),
        (vec![none(), none(), none()], vec!["L1.unattached_post"])
    );
    // Where the event is not clear (voices, a repeat, a variable ...): a finding; they wait
    // for the next event.
    for music in [
        "\\ff << { c''2 } \\\\ { a'2 } >> a'2",
        "\\ff \\repeat volta 2 { c''2 } a'2",
        "\\ff \\new Voice { c''2 } a'2",
    ] {
        let (_, rules) = standalone(music);
        assert!(rules.contains(&"L1.unattached_post"), "{music}: {rules:?}");
    }
    // The editor's parse has none of this.
    let editor = parse_detailed(&format!("{HEAD}m = {{ c''1 | \\fermata }}\n")).expect("parsed");
    assert!(editor.findings.iter().all(|f| !f.rule.ends_with("_post")));
}

#[test]
fn finger_numbers_that_look_like_durations_are_arguments() {
    // LilyPond reads the number after `\finger` / `\rightHandFinger` as the argument, also
    // one that could be a length (1, 2, 4, 8, 16 ...).
    let source = format!(
        "{HEAD}rh.1 = {{ c''2\\finger 2 d''2 }}\nrh.2 = {{ c'1\\rightHandFinger 1 }}\n\
         rh.3 = {{ c'4\\finger 4 d'4^\\finger 16 e'4\\finger 3 f'4 }}\n\
         rh.4 = {{ c'2 \\clef bass \\finger 2 c2 }}\n"
    );
    let score = parse_detailed(&source).expect("parsed");
    assert!(
        score.findings.iter().all(|f| f.rule != "L1.syntax"),
        "{:?}",
        score.findings
    );
    let lily = |label: usize| -> Vec<Vec<String>> {
        let Bar::Structured(bar) = &score.score.measures[label].bars["rh"] else {
            panic!("structured bar")
        };
        bar.items
            .iter()
            .map(|item| match item {
                Item::Note(n) => n
                    .post
                    .iter()
                    .flatten()
                    .map(|p| match p {
                        ariolos_score::model::Post::Verbatim { lily } => lily.clone(),
                        other => format!("{other:?}"),
                    })
                    .collect(),
                Item::Clef(_) => vec!["clef".to_string()],
                Item::Verbatim(v) => vec![format!("{}: {}", v.kind, v.lily)],
                other => panic!("not a note: {other:?}"),
            })
            .collect()
    };
    assert_eq!(lily(0), [vec!["\\finger 2"], vec![]]);
    assert_eq!(lily(1), [vec!["\\rightHandFinger 1"]]);
    assert_eq!(
        lily(2),
        [
            vec!["\\finger 4"],
            vec!["^\\finger 16"],
            vec!["\\finger 3"],
            vec![]
        ]
    );
    // With no event before it, the function and its number are one item.
    assert_eq!(
        lily(3),
        [
            vec![],
            vec!["clef".to_string()],
            vec!["command:finger: \\finger 2".to_string()],
            vec![]
        ]
    );
    let printed = print_score(&score.score).expect("printed");
    assert!(printed.contains("c''2\\finger 2 d''2"), "{printed}");
    assert_eq!(parse(&printed).expect("parses"), score.score);
    // The export parse reads it the same in free music: two notes, not three.
    let (posts, _) = standalone("\\time 2/4 c''2\\finger 2 d''2");
    assert_eq!(posts.len(), 2, "{posts:?}");
}

#[test]
fn export_parse_reads_drum_bars_in_short_polyphonic_form() {
    use ariolos_score::parse_export;
    // `<< >>` in drum music: the editor keeps such a bar text-only, its whole value as text;
    // the export parse reads its music.
    let source = format!(
        "{HEAD}dr.1 = \\drummode {{ << {{ hh8 hh8 hh8 hh8 hh8 hh8 hh8 hh8 }} \\\\ {{ bd4 sn4 bd4 sn4 }} >> }}\n\
         dr.2 = \\drummode {{ <bd hh>4 sn4 bd4 sn4 }}\n\
         dr.3 = \\drummode {{ << {{ hh4 hh4 hh4 hh4 }} \\\\ {{ bd2 sn2 }} >> }}\n"
    );
    let editor = parse(&source).expect("parsed");
    assert_eq!(editor.measures.len(), 3);
    let Bar::TextOnly(first) = &editor.measures[0].bars["dr"] else {
        panic!("text-only bar")
    };
    assert!(first.lily.ends_with(">> }"), "{}", first.lily);
    assert!(matches!(editor.measures[1].bars["dr"], Bar::Structured(_)));
    assert!(matches!(editor.measures[2].bars["dr"], Bar::TextOnly(_)));
    assert_eq!(
        print_score(&editor).unwrap().matches("\\drummode").count(),
        3
    );
    let parsed = parse_export(&source).expect("parsed");
    let score = &parsed.parsed.score;
    assert_eq!(score.measures.len(), 3);
    assert!(matches!(score.measures[1].bars["dr"], Bar::Structured(_)));
    assert_eq!(parsed.text_bars.len(), 2);
    for text_bar in &parsed.text_bars {
        let [Item::Mode(m)] = text_bar.items.as_slice() else {
            panic!("one drum-mode item: {:?}", text_bar.items)
        };
        let Item::Seq(seq) = &*m.music else {
            panic!("braced music")
        };
        let [Item::Sim(sim)] = seq.items.as_slice() else {
            panic!("<< >> in the braces")
        };
        let seps = sim
            .items
            .iter()
            .filter(|i| matches!(i, Item::VoiceSep(_)))
            .count();
        assert_eq!(seps, 1);
    }
    // Every drum note has its head-token offset.
    let notes = parsed
        .parsed
        .positions
        .iter()
        .filter(|(p, _)| p.starts_with("/text/"))
        .count();
    assert_eq!(notes, 12 + 6);
}

#[test]
fn export_parse_reads_chord_mode_as_note_chords() {
    use ariolos_score::model::{ContextKeyword, Step};
    use ariolos_score::parse_export;
    let source = format!("{HEAD}pad = \\chordmode {{ c1:m7 f,2:7/a q4 r4 }}\nnames = \\chords {{ g1 }}\nrel = \\relative c'' {{ \\chordmode {{ e1 }} }}\nodd = \\chordmode {{ c1 bd1 }}\nwritten = \\chordmode {{ <c e g>1 c1 <ef' g'>1 q1 r1 2 }}\nspaced = \\chordmode {{ c4:m7 4 8 c1:9 ^7 c2:7 m r2 }}\ncaret = \\chordmode {{ c1:7 ^ | d1 }}\n");
    // The editor keeps chord mode as text.
    let editor = parse(&source).expect("parsed");
    let Top::Assign(a) = &editor.head[0] else {
        panic!("assignment")
    };
    assert!(matches!(&a.value, Item::Verbatim(v) if v.kind == "chord"));

    let parsed = parse_export(&source).expect("parsed");
    let value = |k: usize| match &parsed.parsed.score.head[k] {
        Top::Assign(a) => &a.value,
        other => panic!("assignment: {other:?}"),
    };
    let spell = |item: &Item| -> Vec<(Step, i8, i8)> {
        let Item::Chord(c) = item else {
            panic!("chord: {item:?}")
        };
        c.notes
            .iter()
            .map(|n| {
                let p = n.pitch.as_ref().unwrap();
                (p.step, p.alter.halves() / 2, p.octave.unwrap())
            })
            .collect()
    };
    let Item::Seq(pad) = value(0) else {
        panic!("sequence")
    };
    // Chord mode reads `c` as C4; `:m7` spells the chord tones.
    assert_eq!(
        spell(&pad.items[0]),
        [
            (Step::C, 0, 4),
            (Step::E, -1, 4),
            (Step::G, 0, 4),
            (Step::B, -1, 4)
        ]
    );
    // `/a` puts the chord tone A at the bottom; the tones between it and the next F move down.
    assert_eq!(
        spell(&pad.items[1]),
        [
            (Step::A, 0, 2),
            (Step::C, 0, 3),
            (Step::E, -1, 3),
            (Step::F, 0, 3)
        ]
    );
    // `q` repeats the last chord.
    assert_eq!(spell(&pad.items[2]), spell(&pad.items[1]));
    assert!(matches!(pad.items[3], Item::Rest(_)));
    // `\chords` is chord mode in a new ChordNames context.
    let Item::Context(c) = value(1) else {
        panic!("context")
    };
    assert_eq!(
        (c.keyword, c.context.as_str()),
        (ContextKeyword::New, "ChordNames")
    );
    // `\relative` does not apply to chord mode.
    let Item::Seq(rel) = value(2) else {
        panic!("sequence")
    };
    let Item::Seq(rel) = &rel.items[0] else {
        panic!("chord-mode sequence")
    };
    assert_eq!(spell(&rel.items[0])[0], (Step::E, 0, 4));
    // Music chord mode cannot read stays text (`bd` is no note name).
    assert!(matches!(value(3), Item::Verbatim(v) if v.kind == "chord"));
    // A note chord in chord mode keeps its written pitches; `q` repeats it.
    let Item::Seq(written) = value(4) else {
        panic!("sequence")
    };
    assert_eq!(
        spell(&written.items[0]),
        [(Step::C, 0, 3), (Step::E, 0, 3), (Step::G, 0, 3)]
    );
    assert_eq!(spell(&written.items[1])[0], (Step::C, 0, 4));
    assert_eq!(
        spell(&written.items[2]),
        [(Step::E, -1, 4), (Step::G, 0, 4)]
    );
    assert_eq!(spell(&written.items[3]), spell(&written.items[2]));
    // A bare duration repeats the last chord, also after a rest.
    assert_eq!(spell(&written.items[5]), spell(&written.items[2]));
    // Modifiers go on after a space, as in LilyPond: `c4:m7 4 8` adds the fourth and the
    // octave, `^7` removes the seventh, `m` makes the chord minor.
    let Item::Seq(spaced) = value(5) else {
        panic!("sequence")
    };
    assert_eq!(spaced.items.len(), 4);
    let steps = |item: &Item| -> Vec<(Step, i8)> {
        spell(item).into_iter().map(|(s, a, _)| (s, a)).collect()
    };
    assert_eq!(
        steps(&spaced.items[0]),
        [
            (Step::C, 0),
            (Step::E, -1),
            (Step::F, 0),
            (Step::G, 0),
            (Step::B, -1),
            (Step::C, 0)
        ]
    );
    assert_eq!(
        steps(&spaced.items[1]),
        [(Step::C, 0), (Step::E, 0), (Step::G, 0), (Step::D, 0)]
    );
    assert_eq!(
        steps(&spaced.items[2]),
        [(Step::C, 0), (Step::E, -1), (Step::G, 0), (Step::B, -1)]
    );
    // `^ |`: the caret removes nothing and `|` is a bar check (LilyPond warns when it fails).
    let Item::Seq(caret) = value(6) else {
        panic!("sequence")
    };
    assert_eq!(caret.items.len(), 3);
    assert_eq!(
        steps(&caret.items[0]),
        [(Step::C, 0), (Step::E, 0), (Step::G, 0), (Step::B, -1)]
    );
    assert!(matches!(caret.items[1], Item::Barcheck(_)));
    assert_eq!(steps(&caret.items[2])[0], (Step::D, 0));
    // A chord-mode chord has its root's offset; its notes have none.
    let offsets: Vec<(&str, String)> = parsed
        .parsed
        .positions
        .iter()
        .filter(|(p, _)| p.starts_with("/head/0/"))
        .map(|(p, o)| (p.as_str(), source.chars().skip(*o).take(2).collect()))
        .collect();
    assert_eq!(
        offsets,
        [
            ("/head/0/value/items/0", "c1".to_string()),
            ("/head/0/value/items/1", "f,".to_string()),
            ("/head/0/value/items/3", "r4".to_string()),
        ]
    );
}

#[test]
fn export_parse_lets_variables_shadow_built_ins() {
    use ariolos_score::parse_export;
    // LilyPond 2.26 plays `\coda` as the variable once `coda` is assigned; before that, and
    // in the assigned value itself, it is the built-in mark.
    let source = format!(
        "{HEAD}intro = {{ \\coda c'4 }}\ncoda = {{ \\coda g'4 }}\nmusic = {{ \\intro \\coda \\segno }}\nend = {{ \\coda e'4 \\segno }}\n"
    );
    let parsed = parse_export(&source).expect("parsed");
    let items = |k: usize| -> Vec<String> {
        let Top::Assign(a) = &parsed.parsed.score.head[k] else {
            panic!("assignment")
        };
        let Item::Seq(seq) = &a.value else {
            panic!("sequence")
        };
        seq.items
            .iter()
            .map(|item| match item {
                Item::Ref(r) => format!("ref {}", r.name),
                Item::Note(_) => "note".to_string(),
                _ => "other".to_string(),
            })
            .collect()
    };
    // The built-in mark goes to the next note.
    assert_eq!(items(0), ["note"]);
    assert_eq!(items(1), ["note"]);
    // `\\segno` after a reference: LilyPond engraves it on the variable's last event, which
    // the parse does not see (dropped, `L1.unattached_post`).
    assert_eq!(items(2), ["ref intro", "ref coda"]);
    assert!(parsed
        .parsed
        .findings
        .iter()
        .any(|f| f.rule == "L1.unattached_post" && f.location == "music"));
    // After a note it is the note's.
    assert_eq!(items(3), ["ref coda", "note"]);
    // The editor model is unchanged.
    let Top::Assign(a) = &parse(&source).expect("parsed").head[2] else {
        panic!("assignment")
    };
    let Item::Seq(seq) = &a.value else {
        panic!("sequence")
    };
    assert!(!matches!(seq.items[1], Item::Ref(_)));
}

#[test]
fn bare_duration_repeats_the_preceding_note_or_chord() {
    use ariolos_score::parse_export;
    // Expected values are LilyPond 2.26's MIDI for the same music.
    let source = format!(
        "{HEAD}rh.one = {{ c'4 <d' f'>4-. r4 4 }}\n\
         dr.one = \\drummode {{ <bd sn>4 4 hh4 4 }}\n\
         rh.two = {{ 2 <e' g'>4 q4 }}\n\
         dr.two = \\drummode {{ 4 sn4 8 8 4 }}\n\
         up.one = {{ 2 r2 }}\n\
         free = {{ <c' e'>4 4 c'4 d'4\\rest 4 }}\n"
    );
    let heads = |item: &Item| -> Vec<String> {
        let one = |p: Option<&ariolos_score::model::Pitch>, d: Option<&String>| match (p, d) {
            (Some(p), _) => format!("{:?}{}", p.step, p.octave.unwrap()),
            (None, Some(d)) => d.clone(),
            (None, None) => "rest".to_string(),
        };
        match item {
            Item::Note(n) => vec![one(n.pitch.as_ref(), n.drum.as_ref())],
            Item::Chord(c) => c
                .notes
                .iter()
                .map(|n| one(n.pitch.as_ref(), n.drum.as_ref()))
                .collect(),
            Item::Rest(_) => vec!["rest".to_string()],
            other => panic!("event: {other:?}"),
        }
    };
    let all = |items: &[Item]| -> Vec<Vec<String>> { items.iter().map(heads).collect() };
    let v = |x: &[&str]| -> Vec<String> { x.iter().map(|s| s.to_string()).collect() };
    let df = v(&["D4", "F4"]);
    // The editor repeats what the bar holds; a bar that starts with a bare duration is
    // text-only (what it repeats depends on where the bar is played).
    let editor = parse(&source).expect("parsed");
    let Bar::Structured(rh) = &editor.measures[0].bars["rh"] else {
        panic!("structured bar")
    };
    assert_eq!(
        all(&rh.items),
        [v(&["C4"]), df.clone(), v(&["rest"]), df.clone()]
    );
    let Item::Chord(repeat) = &rh.items[3] else {
        panic!("chord")
    };
    assert!(repeat.post.is_none(), "post-events are not repeated");
    let Bar::Structured(dr) = &editor.measures[0].bars["dr"] else {
        panic!("structured bar")
    };
    assert_eq!(
        all(&dr.items),
        [v(&["bd", "sn"]), v(&["bd", "sn"]), v(&["hh"]), v(&["hh"])]
    );
    for (m, s) in [(1, "rh"), (1, "dr"), (0, "up")] {
        let Bar::TextOnly(b) = &editor.measures[m].bars[s] else {
            panic!("text-only bar {s}")
        };
        assert_eq!(b.reason, "duration without a pitch");
    }
    // The export reads such a bar after the end of its stream's previous bar.
    let parsed = parse_export(&source).expect("parsed");
    let text_bar = |s: &str| parsed.text_bars.iter().find(|c| c.stream == s);
    let rh_two = all(&text_bar("rh").expect("rh.two read").items);
    assert_eq!(rh_two, [df, v(&["E4", "G4"]), v(&["E4", "G4"])]);
    let [Item::Mode(m)] = text_bar("dr").expect("dr.two read").items.as_slice() else {
        panic!("drum mode")
    };
    let Item::Seq(seq) = &*m.music else {
        panic!("braced music")
    };
    assert_eq!(
        all(&seq.items),
        [v(&["hh"]), v(&["sn"]), v(&["sn"]), v(&["sn"]), v(&["sn"])]
    );
    // Nothing to repeat: no reading (the exporter refuses the bar if it is played).
    assert!(text_bar("up").is_none());
    // In free music too; a pitched rest is not repeated.
    let score = &parsed.parsed.score;
    let Some(Top::Assign(a)) = score
        .head
        .iter()
        .chain(&score.tail)
        .find(|t| matches!(t, Top::Assign(a) if a.name == "free"))
    else {
        panic!("assignment")
    };
    let Item::Seq(free) = &a.value else {
        panic!("sequence")
    };
    assert_eq!(
        all(&free.items),
        [
            v(&["C4", "E4"]),
            v(&["C4", "E4"]),
            v(&["C4"]),
            v(&["rest"]),
            v(&["C4"])
        ]
    );
}

#[test]
fn export_parse_reads_slurs_with_spanner_ids() {
    use ariolos_score::model::Post;
    use ariolos_score::parse_export;
    // `\=1(`: the id is no length. A symbol id is written as a string or `#'name`.
    let source = format!(
        "{HEAD}m = {{ c''4\\=1( d''\\=2( e''\\=2) f''\\=1\\) g''1\\=\"a\"( a''\\=#'a) }}\nb.1 = {{ c''4\\=1( d'' e'' f''\\=1) }}\n"
    );
    let parsed = parse_export(&source).expect("parsed");
    let Top::Assign(a) = &parsed.parsed.score.head[0] else {
        panic!("assignment")
    };
    let Item::Seq(seq) = &a.value else {
        panic!("sequence")
    };
    let posts: Vec<Vec<String>> = seq
        .items
        .iter()
        .map(|item| match item {
            Item::Note(n) => n
                .post
                .iter()
                .flatten()
                .map(|p| match p {
                    Post::Verbatim { lily } => lily.clone(),
                    other => format!("{other:?}"),
                })
                .collect(),
            other => panic!("note: {other:?}"),
        })
        .collect();
    assert_eq!(
        posts,
        [
            vec!["\\=1("],
            vec!["\\=2("],
            vec!["\\=2)"],
            vec!["\\=1\\)"],
            vec!["\\=\"a\"("],
            vec!["\\=#'a)"]
        ]
    );
    // The bar is read by the export parse too; the editor keeps it text-only (its model has
    // no spanner ids).
    assert_eq!(parsed.text_bars.len(), 1);
    let editor = parse(&source).expect("parsed");
    let Bar::TextOnly(bar) = &editor.measures[0].bars["b"] else {
        panic!("text-only bar")
    };
    assert_eq!(bar.reason, "unsupported token \\");
}

/// LilyPond takes one word or one number after each dot of a name and refuses a part that
/// mixes them (`rh.12a = …`: "unexpected NOTENAME_PITCH, expecting '='"), so such a line
/// defines no bar.
#[test]
fn a_name_part_mixing_digits_and_letters_defines_no_bar() {
    for name in ["rh.12a", "rh.x1"] {
        let source = format!("{HEAD}{name} = {{ c'1 }}\nrh.1 = {{ d'1 }}\n");
        let parsed = parse_detailed(&source).expect("parsed");
        let labels: Vec<&str> = parsed
            .score
            .measures
            .iter()
            .map(|m| m.label.as_str())
            .collect();
        assert_eq!(labels, ["1"], "{name}");
    }
    let source = format!("{HEAD}rh.x = {{ c'1 }}\nrh.1 = {{ d'1 }}\n");
    let parsed = parse_detailed(&source).expect("parsed");
    let labels: Vec<&str> = parsed
        .score
        .measures
        .iter()
        .map(|m| m.label.as_str())
        .collect();
    assert_eq!(labels, ["x", "1"]);
}

/// LilyPond reads the gaps inside a markup as one separator, so the model writes them as one
/// space on one line; strings keep their spaces and a line comment becomes a block comment.
/// Studio compares a chord symbol's text with this form.
#[test]
fn markup_text_is_folded_onto_one_line() {
    use ariolos_score::model::Post;
    let source = format!(
        "{HEAD}rh.1 = {{ c'4^\\markup {{  \\bold \"C  7\"   }} d'4_\\markup\t{{ a % x\r\n b }} e'2 }}\n"
    );
    let parsed = parse_detailed(&source).expect("parsed");
    let Bar::Structured(bar) = &parsed.score.measures[0].bars["rh"] else {
        panic!("structured bar");
    };
    let lily: Vec<String> = (bar.items.iter())
        .filter_map(|item| match item {
            Item::Note(n) => n.post.as_ref(),
            _ => None,
        })
        .flatten()
        .filter_map(|p| match p {
            Post::Markup { lily, .. } => Some(lily.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        lily,
        ["\\markup { \\bold \"C  7\" }", "\\markup { a %{ x %} b }",]
    );
}
