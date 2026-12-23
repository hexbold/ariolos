//! The source guard (`ariolos_lex::guard`): a source is refused when it holds embedded
//! Scheme or a directive that reads an external resource.
//!
//! The groups: directives, Scheme gateways and Guile comments after a gateway
//! (`COMPILE_GUARDS`); `#`, `%` and directive words in comments and strings, which are no
//! gateway, and the gateway forms (`ERROR_NOTICES`); whitespace between a gateway and its
//! datum, word boundaries after the directive words and `\scheme`, the order of the two
//! verdicts, gateways at the end of the input and the blanking of comments and strings
//! (`EDGES`); Scheme data the guard cannot read, which it refuses (`STRICTER`).
//!
//! Verdicts follow Unicode 16.0: space is White_Space plus U+001C..U+001F, word is L*, N* or `_`.

use ariolos_lex::guard::{
    blank_inert, check, command_at, directive_words, has_embedded_scheme, has_forbidden_directive,
    is_space, is_word, scheme_gateways, unreadable_datums, Verdict, DIRECTIVE_ERROR, SCHEME_ERROR,
};

const S: Option<Verdict> = Some(Verdict::Scheme);
const D: Option<Verdict> = Some(Verdict::Directive);
const N: Option<Verdict> = None;

type Vector = (&'static str, &'static str, Option<Verdict>);

const COMPILE_GUARDS: &[Vector] = &[
    ("with-url", "\\markup \\with-url #\"http://evil\" \"x\"", D),
    (
        "with-url after the version",
        "\\version \"2.26.0\"\n{ c4 }\n\\markup \\with-url #\"http://x\" \"y\"",
        D,
    ),
    ("epsfile", "\\epsfile #X #Y #\"a.eps\"", D),
    ("image", "\\markup \\image #\"a.png\"", D),
    ("verbatim-file", "\\markup \\verbatim-file #\"a.ly\"", D),
    ("benign", "\\version \"2.26.0\"\n{ c4 d e f }", N),
    ("set-option", "#(ly:set-option (quote foo))", S),
    (
        "Guile line comment after #, newline",
        "{ c'1\\finger #\n; x\n(begin (display \"x\") 3) }",
        S,
    ),
    (
        "Guile line comment at top level",
        "# ;note\n(display \"x\")\n{ c'1 }",
        S,
    ),
    ("Guile datum comment", "# #;x (display \"x\")\n{ c'1 }", S),
    ("Guile block comment", "#|x|# (display \"x\")", S),
    ("Guile bang comment after $", "$#!x!# (display \"x\")", S),
    ("commented Guile comment", "{ c'1 }\n% #;x\n", N),
    ("override with ##f", "\\override X.y = ##f", N),
    ("string with # ;", "{ c'1^\"# ;\" }", N),
    ("system call", "#(system \"escape\")", S),
    ("include then Scheme", "\\include \"/outside\" #(+ 1 2)", S),
];

const ERROR_NOTICES: &[Vector] = &[
    (
        "sharp chord name in a harmony comment",
        "\\version \"2.26.0\"\n% Bar 3: Bm7 -> E7/G# (V65/V), crest on g-sharp\n{ c4 }\n",
        N,
    ),
    (
        "sharp in a string",
        "\\header { title = \"Prelude in C# (BWV 000)\" }\n{ c4 }\n",
        N,
    ),
    ("gateway #(", "#(display \"x\")", S),
    ("gateway # (", "# (display \"x\")", S),
    ("gateway #, newline, (", "#\n(display \"x\")", S),
    ("gateway $(", "$(display 1)", S),
    ("gateway #`", "#`(1 2)", S),
    ("gateway \\scheme", "\\scheme x", S),
    ("percent in a string is no comment", "\"a%b\" #(evil)", S),
    ("code after a block comment", "%{ block %} #(evil)", S),
    ("Scheme inside a block comment", "%{ #(inert) %}\n{ c4 }", N),
    ("Scheme inside a line comment", "% line #(inert)\n{ c4 }", N),
    (
        "carriage return ends a comment",
        "% line\r#(evil)\n{ c4 }",
        S,
    ),
    ("CR LF ends it once", "% line #(inert)\r\n{ c4 }", N),
    (
        "low-octave slur and safe literal",
        "{ a,( b, c) }\n\\override X.color = #red",
        N,
    ),
    (
        "with-url in code",
        "\\markup \\with-url #\"http://x\" \"y\"",
        D,
    ),
    (
        "with-url in a comment",
        "% mentions \\with-url harmlessly\n{ c4 }",
        N,
    ),
];

const EDGES: &[Vector] = &[
    ("empty", "", N),
    // Whitespace between the gateway and its datum: U+001C..U+001F, U+0085, U+00A0 and the
    // other `White_Space` characters are skipped; U+200B and U+180E are not whitespace
    ("U+001C between # and (", "#\u{1c}(", S),
    ("U+001F between $ and `", "$\u{1f}`", S),
    ("U+001D before a Guile comment", "#\u{1d};", S),
    ("vertical tab", "#\u{b}(", S),
    ("form feed", "#\u{c}(", S),
    ("next line U+0085", "#\u{85}(", S),
    ("no-break space", "#\u{a0}(", S),
    ("ogham space mark", "#\u{1680}(", S),
    ("line separator", "#\u{2028}(", S),
    ("narrow no-break space", "#\u{202f}(", S),
    ("ideographic space", "#\u{3000}(", S),
    ("mixed spaces", "# \t\r\n\u{1c}\u{2003}(", S),
    // A directive word ends before any character that is not a letter, a number or `_`:
    // U+0345 is Mn, so `\image` followed by it is the directive
    ("\\image then U+0345", "\\image\u{345}", D),
    (
        "\\image then U+0345 and argument",
        "\\image\u{345} #\"a.png\"",
        D,
    ),
    ("\\image then circled letter", "\\image\u{24b6}", D),
    ("\\image then Hebrew point", "\\image\u{5b0}", D),
    ("\\image then middle dot", "\\image\u{b7}", D),
    ("\\image then emoji", "\\image\u{1f600}", D),
    ("\\image then e acute", "\\image\u{e9}", N),
    ("\\image then superscript two", "\\image\u{b2}", N),
    ("\\image then roman numeral", "\\image\u{2160}", N),
    ("\\image then Linear B syllable", "\\image\u{10000}", N),
    ("\\image then underscore", "\\image_", N),
    ("\\image then digit", "\\image1", N),
    ("\\image then letter", "\\images", N),
    ("\\image at the end", "x \\image", D),
    ("\\image twice", "\\image\\image", D),
    ("double backslash", "\\\\image", D),
    ("other case", "\\Image", N),
    ("with-url then dash", "\\with-url-x", D),
    ("with-url then letter", "\\with-urlx", N),
    ("epsfile then digit", "\\epsfile2", N),
    ("verbatim without file", "\\verbatim #\"x\"", N),
    ("verbatim-file then letter", "\\verbatim-filex", N),
    // \scheme
    ("\\scheme at the end of the input", "\\scheme", S),
    ("\\scheme after code", "{ c4 } \\scheme", S),
    ("\\scheme then semicolon", "\\scheme;", S),
    ("\\scheme then letter", "\\schemey", N),
    ("\\scheme then underscore", "\\scheme_", N),
    ("\\scheme then e acute", "\\scheme\u{e9}", N),
    ("\\scheme then U+0345", "\\scheme\u{345}", S),
    ("\\scheme in a comment", "% \\scheme", N),
    ("\\scheme in a string", "\"\\scheme\"", N),
    // order: Scheme first
    ("directive then Scheme", "\\image #(x)", S),
    ("directive, newline, Scheme", "\\with-url #\"u\"\n#(x)", S),
    ("Scheme then directive", "#(x) \\image", S),
    // gateways
    ("# at the end", "{ c4 } #", N),
    ("$ at the end", "$", N),
    ("# and spaces at the end", "# \n ", N),
    ("##", "##t ##f", N),
    ("#;", "#;", S),
    ("##;", "##;", S),
    ("##|", "##|", S),
    ("##!", "##!", S),
    ("#! alone", "#!", N),
    ("# #!", "# #!", S),
    ("#'", "#'(1 2)", N),
    ("$ then (", "$ (x)", S),
    ("$ then `", "$\n`x", S),
    // the blanker
    ("unclosed block comment", "%{ #(x)", N),
    ("stray %} starts a line comment", "%} #(x)", N),
    ("empty block comment", "%{%} #(x)", S),
    ("percent brace brace", "%{} #(x) %}", N),
    ("block comments do not nest", "%{ %{ #(x) %} #(y)", S),
    ("two block comments", "%{ a %} %{ b %} #(x)", S),
    ("percent in a string", "\"%{\" #(x)", S),
    ("quote in a line comment", "% \"\n#(x)", S),
    ("quote in a block comment", "%{ \" %} #(x)", S),
    ("escaped quote stays in the string", "\"a\\\"#(x)\"", N),
    ("escaped backslash ends the string", "\"a\\\\\" #(x)", S),
    ("backslash at the end of the input", "\"a\\", N),
    ("string with an escaped newline", "\"a\\\n#(x)\"", N),
    ("string over two lines", "\"#(x)\n#(y)\"", N),
    ("unclosed string", "\"#(x)", N),
    ("CR in a block comment", "%{ \r #(x) %}", N),
    ("CR in a string", "\"\r#(x)\"", N),
    (
        "CR ends the comment before a directive",
        "% a\r\\with-url",
        D,
    ),
    ("CR LF before a directive", "% a\r\n\\with-url", D),
    (
        "line separator does not end a comment",
        "% c\u{2028}#(x)",
        N,
    ),
    ("next line does not end a comment", "% c\u{85}#(x)", N),
    ("form feed does not end a comment", "% c\u{c}#(x)", N),
    ("percent at the end", "%", N),
    ("percent brace at the end", "%{", N),
];

/// Datums after `#` or `$` the guard cannot read as Guile does (`unreadable_datums`) are
/// refused, first the bypasses (Guile reads `%x` as a symbol, so the code after it is live).
/// Then the readable forms, which every tracked `.ly` file stays within.
const STRICTER: &[Vector] = &[
    (
        "percent symbol hides Scheme",
        "y = #'%x #(ly:message \"x\")",
        S,
    ),
    ("percent brace symbol", "y = $'%{ #(x) %}", S),
    ("percent in a token", "y = #'a%b #(x)", S),
    ("percent in a quoted list", "y = #'(a %b) #(x)", S),
    ("Guile comment in a quoted list", "y = #'(a ;b\n)", S),
    ("character literal", "y = ##\\% #(x)", S),
    ("unknown string escape", "y = #\"\\q\"", S),
    ("unclosed datum string", "y = #\"a", S),
    ("unclosed quoted list", "y = #'(a b", S),
    ("token then brace", "\\markup { \\fontsize #2}", S),
    ("quote in a list", "#'(a 'b)", S),
    ("Guile keyword", "##:x", S),
    ("hex number", "##x2605", S),
    ("non-ASCII token", "#'gr\u{f6}\u{df}e", S),
    ("no-break space before the datum", "#\u{a0}x", S),
    ("zero-width space", "#\u{200b}(", S),
    ("mongolian vowel separator", "#\u{180e}(", S),
    ("byte order mark", "#\u{feff}(", S),
    ("combining mark", "#\u{301}(", S),
    ("emoji", "#\u{1f600}(", S),
    ("###", "###", S),
    ("#| alone", "#|", S),
    ("#,", "#,(x)", S),
    ("# then a comment then (", "# %c\n(x)", S),
    ("# then a block comment then (", "# %{ c %}(x)", S),
    (
        "readable forms",
        "\\override X.y = ##f \\override X.z = ##true\n\\tag #'part { c4 }",
        N,
    ),
    (
        "readable numbers",
        "\\markup \\fontsize #-2.5 \\vspace #1/2 { x }",
        N,
    ),
    (
        "readable lists",
        "\\shape #'((0 . 0) (0.5 . -1) (\"a\\\"%\" #t))Slur",
        N,
    ),
    (
        "readable identifiers",
        "\\override X.color = #red \\override X.s = #ly:x::y",
        N,
    ),
    (
        "readable string with escapes",
        "\\set Staff.instrumentName = #\"V\\\\ \\\"I\\\"\"%c",
        N,
    ),
    (
        "readable before a delimiter",
        "#'a(c4) #'b\"s\" $x\n#\n'y",
        N,
    ),
];

fn run(group: &[Vector]) {
    for &(label, source, want) in group {
        assert_eq!(check(source), want, "{label}: {source:?}");
        let scheme = has_embedded_scheme(source);
        assert_eq!(scheme, want == S, "{label}: has_embedded_scheme {source:?}");
        let directive = has_forbidden_directive(source);
        match want {
            Some(Verdict::Scheme) => {}
            Some(Verdict::Directive) => assert!(directive, "{label}: {source:?}"),
            None => assert!(!directive, "{label}: {source:?}"),
        }
    }
}

#[test]
fn compile_guard_vectors() {
    run(COMPILE_GUARDS);
}

#[test]
fn error_notice_vectors() {
    run(ERROR_NOTICES);
}

#[test]
fn edge_vectors() {
    run(EDGES);
}

#[test]
fn stricter_vectors() {
    run(STRICTER);
    let text = "#'%x\n##t #'(a %b)\n$c ##x";
    assert_eq!(
        unreadable_datums(&chars(text), &blank_inert(text)),
        [0, 9, 21]
    );
}

#[test]
fn big_sources_are_not_a_verdict_by_size() {
    // a size cap is not the guard's; the guard only reads the text
    let padded = format!("\\version \"2.26.0\"\n{}", "% pad\n".repeat(200_000));
    assert_eq!(check(&padded), N);
    assert_eq!(check(&"a".repeat(1_000_001)), N);
}

#[test]
fn verdict_messages() {
    assert_eq!(SCHEME_ERROR, "error: embedded Scheme is not permitted");
    assert_eq!(
        DIRECTIVE_ERROR,
        "error: external-resource directives are not permitted"
    );
    assert_eq!(Verdict::Scheme.message(), SCHEME_ERROR);
    assert_eq!(Verdict::Directive.message(), DIRECTIVE_ERROR);
}

fn fnv(chars: impl Iterator<Item = char>) -> (usize, u64) {
    let mut n = 0;
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for c in chars {
        n += 1;
        h = (h ^ u64::from(c)).wrapping_mul(0x0100_0000_01b3);
    }
    (n, h)
}

#[test]
fn space_is_white_space_and_word_is_letter_number_or_underscore_in_unicode_16() {
    // Count and FNV-1a of the code points (no surrogates) in `White_Space` plus U+001C..U+001F,
    // and in general categories L* and N* plus `_`, of Unicode 16.0.
    let all = (0..=0x10FFFFu32).filter_map(char::from_u32);
    assert_eq!(
        fnv(all.clone().filter(|&c| is_space(c))),
        (29, 0x4386_d9a1_1e74_87c9)
    );
    assert_eq!(
        fnv(all.filter(|&c| is_word(c))),
        (142_940, 0x3104_d43c_93ae_c983)
    );
    assert!(is_word('_') && is_word('a') && is_word('\u{e9}') && !is_word('-'));
    assert!(is_space('\u{1c}') && is_space('\u{85}') && !is_space('\u{200b}'));
}

fn chars(s: &str) -> Vec<char> {
    s.chars().collect()
}

#[test]
fn command_at_wants_a_word_boundary() {
    let t = chars("x \\image y\\images\\image");
    assert!(command_at(&t, 2, "\\image"));
    assert!(!command_at(&t, 1, "\\image"));
    assert!(!command_at(&t, 10, "\\image")); // \images
    assert!(command_at(&t, 17, "\\image")); // the end
    assert!(!command_at(&chars("x \\ima"), 2, "\\image")); // cut off
    assert!(!command_at(&t, 99, "\\image")); // beyond the end
    let t = chars("\\image\u{345}");
    assert!(command_at(&t, 0, "\\image"));
    let t = chars("\\image\u{24b6}\\image\u{e9}");
    assert!(command_at(&t, 0, "\\image"));
    assert!(!command_at(&t, 7, "\\image"));
}

#[test]
fn positions_are_char_indexes_in_source_order() {
    // the indexes count code points, not bytes: the e acute is two bytes
    let source = "\u{e9} # (a) \\scheme $`b % #(c)\n\\image \\with-url \\epsfile \\verbatim-file";
    let blanked = blank_inert(source);
    assert_eq!(scheme_gateways(&blanked), [2, 8, 16]);
    assert_eq!(directive_words(&blanked), [27, 34, 44, 53]);
    assert_eq!(blanked[2], '#');
    assert_eq!(blanked[8], '\\');
    assert_eq!(blanked[16], '$');
    assert!(scheme_gateways(&chars("")).is_empty());
    assert!(directive_words(&chars("")).is_empty());
}

#[test]
fn blank_inert_keeps_lines_and_delimiters() {
    let source = "a % c #(x)\n%{ b\n%} \"s #(y)\\\"\n\" z";
    let blanked: String = blank_inert(source).into_iter().collect();
    let want = format!(
        "a %{}\n%{{{}\n%}} \"{}\n\" z",
        " ".repeat(7),
        " ".repeat(2),
        " ".repeat(8)
    );
    assert_eq!(blanked, want);
    assert_eq!(blanked.chars().count(), source.chars().count());
    assert_eq!(blanked.matches('\n').count(), source.matches('\n').count());
}

#[test]
fn long_inputs_run_in_linear_time() {
    // each # skips only the whitespace before the next character; a datum is read once
    let spaced = "# ".repeat(500_000);
    assert_eq!(check(&spaced), S);
    assert_eq!(check(&format!("{spaced}(")), S);
    assert_eq!(check(&"#'(a ".repeat(200_000)), S);
    assert_eq!(check(&"#'(a) ##t ".repeat(100_000)), N);
    let slashes = "\\".repeat(1_000_000);
    assert_eq!(check(&slashes), N);
    assert_eq!(check(&"\\images".repeat(100_000)), N);
    assert_eq!(check(&"\\image ".repeat(100_000)), D);
}
