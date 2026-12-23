//! Tempo marks, section labels and texts too long for the line they stand on: a tempo mark or a
//! text wider than the line from its place wraps between words (`marks::wrap_marks`), and a bar
//! that is wider than its line only because its texts want one row gives that row up
//! (`layout::give_way`). Nothing leaves the staff's end or the paper, and no word is lost, in
//! both fonts and at every staff size.

use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::engrave_with_font;
use ariolos_engrave::font::MusicFont;
use ariolos_engrave::layout::Options;
use ariolos_engrave::scene::{Item, Role, Shape, System};

const SIZES: [f32; 6] = [1.2, 1.75, 2.2, 2.6, 3.0, 3.6];

fn fixture(name: &str) -> String {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/m4/{name}.ly"));
    std::fs::read_to_string(path).unwrap()
}

/// A piece of two bars of quarter notes with `before` in front of its music and `on` after its
/// first note.
fn piece(before: &str, on: &str) -> String {
    format!(
        "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ title = \"T\" tagline = ##f }}\n\
         mel.1 = {{ c''4{on} d''4 e''4 f''4 }}\nmel.2 = {{ c''1 }}\n\
         mel = {{ \\clef treble \\key c \\major \\time 4/4 {before} \\mel.1 | \\mel.2 | \\bar \"|.\" }}\n\
         \\score {{ \\new Staff \\mel \\layout {{}} \\midi {{}} }}\n"
    )
}

/// `check` on every system of `src`, in both fonts at every size: the system, the right end of
/// its staff lines, and where it is.
fn each_system(src: &str, check: impl Fn(&System, f32, MusicFont, &str)) {
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        for mm in SIZES {
            let (eng, _) = engrave_with_font(src, &Options { staff_space_mm: mm, ..Options::default() }, font).unwrap();
            for s in eng.pages.iter().flat_map(|p| &p.systems) {
                let lines = s.items.iter().filter(|it| it.role == Role::StaffLine);
                let end = lines.map(|it| item_bounds(&it.shape, font.font()).x1).fold(f32::NEG_INFINITY, f32::max);
                check(s, end, font, &format!("{font:?} {mm} mm"));
            }
        }
    }
}

/// The words of a system's texts that belong to a mark of the score (a bar number does not).
fn texts(s: &System) -> Vec<(&Item, String)> {
    let of = |it: &Item| match &it.shape {
        Shape::Text { text, .. } => Some(text.to_string()),
        _ => None,
    };
    s.items.iter().filter(|it| it.element.is_some()).filter_map(|it| Some((it, of(it)?))).collect()
}

/// Every text ends before the staff does, none lies on another, and together they read `words`
/// `times` over the piece.
fn stays_on_its_line(src: &str, words: &str, times: usize) {
    each_system(src, |s, end, font, at| {
        let mut read = String::new();
        let mut boxes: Vec<ariolos_engrave::scene::Rect> = Vec::new();
        for (it, text) in texts(s) {
            let b = item_bounds(&it.shape, font.font());
            assert!(b.x1 < end + 0.05, "{at}: {text:?} ends {:.1} past the staff", b.x1 - end);
            for o in &boxes {
                let on = b.x0.max(o.x0) + 0.05 < b.x1.min(o.x1) && b.y0.max(o.y0) + 0.05 < b.y1.min(o.y1);
                assert!(!on, "{at}: {text:?} lies on another text");
            }
            boxes.push(b);
            read.push_str(&text);
            read.push(' ');
        }
        let plain = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
        if !read.is_empty() {
            assert_eq!(plain(&read), plain(&vec![words; times].join(" ")), "{at}");
        }
    });
}

const LONG: &str = "Andante con moto, sempre cantabile e molto espressivo, ma senza rallentare, dolcissimo e legatissimo";

#[test]
fn a_long_tempo_text_wraps_over_its_staff() {
    stays_on_its_line(&fixture("tempo-text-past-line"), LONG, 1);
}

#[test]
fn a_long_text_at_a_note_wraps() {
    stays_on_its_line(&piece("", &format!("^\"{LONG}\"")), LONG, 1);
    stays_on_its_line(&piece("", &format!("_\"{LONG}\"")), LONG, 1);
}

#[test]
fn a_lone_bars_texts_stay_inside_the_line() {
    stays_on_its_line(&fixture("lone-bar-texts-wide"), "dolce e molto espressivo", 4);
}

/// A text that fits its line stands on one.
#[test]
fn a_text_that_fits_keeps_its_line() {
    let src = piece("\\tempo \"Andante con moto\" 4 = 72", "^\"dolce e cantabile\"");
    each_system(&src, |s, _, font, at| {
        let mut ys: Vec<f32> = texts(s).iter().filter(|(_, t)| !t.trim().is_empty()).map(|(it, _)| item_bounds(&it.shape, font.font()).y1).collect();
        ys.sort_by(f32::total_cmp);
        ys.dedup_by(|a, b| (*a - *b).abs() < 1.0);
        assert!(ys.len() <= 2, "{at}: {ys:?}");
    });
}
