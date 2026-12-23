//! The model as MuseScore 4 files: `score.mscx`, `score_style.mss`, `META-INF/container.xml`.

use std::collections::HashSet;

use crate::error::R;
use crate::frac::Frac;
use crate::instruments;
use crate::model::*;
use crate::xmlw::{escape, W};
use crate::FORMAT_VERSION;

/// A4 with LilyPond's 10 mm margins, in inches as MuseScore stores them; the staff space of
/// LilyPond's default 20-point staff (7 mm staff, 1.75 mm space).
const PAGE_WIDTH: f64 = 210.0 / 25.4;
const PAGE_HEIGHT: f64 = 297.0 / 25.4;
const MARGIN: f64 = 10.0 / 25.4;
const SPATIUM_MM: &str = "1.75";

fn inches(v: f64) -> String {
    let s = format!("{v:.6}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

pub fn style(out: &Out) -> String {
    let mut w = W::new();
    w.open_with("museScore", &[("version", FORMAT_VERSION)]);
    w.open("Style");
    w.text("pageWidth", &inches(PAGE_WIDTH));
    w.text("pageHeight", &inches(PAGE_HEIGHT));
    w.text("pagePrintableWidth", &inches(PAGE_WIDTH - 2.0 * MARGIN));
    for k in [
        "pageEvenLeftMargin",
        "pageOddLeftMargin",
        "pageEvenTopMargin",
        "pageEvenBottomMargin",
        "pageOddTopMargin",
        "pageOddBottomMargin",
    ] {
        w.text(k, &inches(MARGIN));
    }
    w.text("spatium", SPATIUM_MM);
    if out.mmrests {
        w.num("createMultiMeasureRests", 1);
        // A single empty measure stays a measure (MuseScore's default 1 draws it as a rest
        // numbered "1"; LilyPond prints a plain rest).
        w.num("minEmptyMeasures", 2);
    }
    // LilyPond prints an instrument name also when there is only one instrument.
    w.num("hideInstrumentNameIfOneInstrument", 0);
    w.close();
    w.close();
    w.finish()
}

pub fn container() -> String {
    let mut w = W::new();
    w.open("container");
    w.open("rootfiles");
    w.empty("rootfile", &[("full-path", "score_style.mss")]);
    w.empty("rootfile", &[("full-path", "score.mscx")]);
    w.close();
    w.close();
    w.finish()
}

fn location(w: &mut W, l: &Loc) {
    w.open("location");
    if l.measures != 0 {
        w.num("measures", l.measures);
    }
    if !l.fractions.is_zero() {
        w.num("fractions", l.fractions);
    }
    if let Some(g) = l.grace {
        w.num("grace", g);
    }
    if l.notes != 0 {
        w.num("notes", l.notes);
    }
    w.close();
}

fn span_inner(w: &mut W, s: &SpanInner) {
    match s {
        SpanInner::Slur => w.empty("Slur", &[]),
        SpanInner::Tie => w.empty("Tie", &[]),
        SpanInner::Gliss => {
            w.open("Glissando");
            w.text("text", "");
            w.num("diagonal", 1);
            w.close();
        }
        SpanInner::HairPin {
            subtype,
            niente,
            above,
            text,
        } => {
            w.open("HairPin");
            w.num("subtype", subtype);
            if *niente {
                w.num("hairpinCircledTip", 1);
            }
            if let Some(t) = text {
                w.text("beginText", t);
            }
            if *above {
                w.text("direction", "up");
            }
            w.close();
        }
        SpanInner::Pedal {
            line_visible,
            begin_hook,
            end_hook,
        } => {
            w.open("Pedal");
            if let Some(h) = end_hook {
                w.num("endHookType", h);
            }
            if let Some(h) = begin_hook {
                w.num("beginHookType", h);
            }
            if !line_visible {
                w.num("lineVisible", 0);
            }
            w.close();
        }
        SpanInner::Ottava(sub) => {
            w.open("Ottava");
            w.text("subtype", sub);
            w.close();
        }
        SpanInner::Trill { placement } => {
            w.open("Trill");
            w.text("subtype", "trill");
            if let Some(below) = placement {
                w.text("placement", if *below { "below" } else { "above" });
            }
            w.open("Ornament");
            w.text("subtype", "noSym");
            w.close();
            w.close();
        }
        SpanInner::Volta {
            text,
            endings,
            hook,
        } => {
            w.open("Volta");
            if *hook {
                w.num("endHookType", 1);
            }
            w.text("beginText", text);
            w.text("endings", endings);
            w.close();
        }
        SpanInner::TextLine { text, below } => {
            w.open("TextLine");
            if let Some(t) = text {
                w.text("beginText", t);
            }
            if *below {
                w.text("placement", "below");
            }
            // The exporter's `<dashes>` (LilyPond's dashed text spanner); MuseScore's text
            // line is solid by default, and exports this one as `<dashes>` again.
            w.text("lineStyle", "dashed");
            w.close();
        }
    }
}

fn spanner(w: &mut W, s: &SpanEl) {
    match s {
        SpanEl::Start(inner, next) => {
            w.open_with("Spanner", &[("type", inner.type_name())]);
            span_inner(w, inner);
            w.open("next");
            location(w, next);
            w.close();
            w.close();
        }
        SpanEl::End(ty, prev) => {
            w.open_with("Spanner", &[("type", ty)]);
            w.open("prev");
            location(w, prev);
            w.close();
            w.close();
        }
    }
}

fn instrument(w: &mut W, i: &InstrOut) {
    w.open_with("Instrument", &[("id", i.template.id)]);
    if !i.long_name.is_empty() {
        w.text("longName", &i.long_name);
    }
    if let Some(s) = i.short_name.as_deref().filter(|s| !s.is_empty()) {
        w.text("shortName", s);
    }
    w.text("trackName", &i.track_name);
    if i.transpose.0 != 0 {
        w.num("transposeDiatonic", i.transpose.0);
    }
    if i.transpose.1 != 0 {
        w.num("transposeChromatic", i.transpose.1);
    }
    w.text("instrumentId", &i.template.instrument_id);
    if let Some(drums) = &i.drums {
        w.num("useDrumset", 1);
        for d in drums {
            w.open_with("Drum", &[("pitch", &d.pitch.to_string())]);
            w.text("head", d.head);
            w.num("line", d.line);
            w.num("voice", 0);
            w.text("name", &d.name);
            w.num("stem", d.stem);
            w.close();
        }
    }
    for (staff, clef) in &i.clefs {
        if *staff == 1 {
            w.text("clef", clef);
        } else {
            w.raw_text_with("clef", &[("staff", &staff.to_string())], clef);
        }
    }
    if i.drums.is_some() || !instruments::sustained(i.program) {
        w.num("singleNoteDynamics", 0);
    }
    for (name, velocity, gate) in instruments::ARTICULATIONS {
        match name {
            Some(n) => w.open_with("Articulation", &[("name", n)]),
            None => w.open("Articulation"),
        }
        w.num("velocity", velocity);
        w.num("gateTime", gate);
        w.close();
    }
    w.open("Channel");
    if i.drums.is_some() {
        w.empty("controller", &[("ctrl", "0"), ("value", "1")]);
        w.empty("controller", &[("ctrl", "32"), ("value", "0")]);
    }
    w.empty("program", &[("value", &i.program.to_string())]);
    w.close();
    w.close();
}

fn note(w: &mut W, n: &NoteOut) {
    w.open("Note");
    if !n.visible {
        w.num("visible", 0);
    }
    if let Some(a) = &n.acc {
        w.open("Accidental");
        w.text("subtype", a.subtype);
        w.num("role", 1);
        if let Some(b) = a.bracket {
            w.num("bracket", b);
        }
        w.close();
    }
    if n.parens {
        w.text("parentheses", "both");
    }
    for f in &n.fingerings {
        w.open("Fingering");
        w.text("text", f);
        w.close();
    }
    if n.let_ring {
        w.empty("LaissezVib", &[]);
    }
    for s in n.spans.iter().filter(|s| !is_gliss(s)) {
        spanner(w, s);
    }
    w.num("pitch", n.pitch);
    w.num("tpc", n.tpc);
    if let Some(t) = n.tpc2 {
        w.num("tpc2", t);
    }
    if n.fixed {
        w.num("fixed", 1);
    }
    if let Some(h) = n.head {
        w.text("head", h);
    }
    if let Some(h) = n.head_type {
        w.text("headType", h);
    }
    for s in n.spans.iter().filter(|s| is_gliss(s)) {
        spanner(w, s);
    }
    w.close();
}

fn is_gliss(s: &SpanEl) -> bool {
    match s {
        SpanEl::Start(i, _) => matches!(i, SpanInner::Gliss),
        SpanEl::End(t, _) => *t == "Glissando",
    }
}

fn chord(w: &mut W, out: &Out, id: usize) {
    let c = &out.chords[id];
    if c.rest {
        w.open("Rest");
        if let Some(b) = c.beam {
            w.text("BeamMode", b);
        }
        if !c.visible {
            w.num("visible", 0);
        }
        if let Some(y) = c.rest_offset {
            w.empty("offset", &[("x", "0"), ("y", &format!("{y}"))]);
        }
        if c.dots > 0 {
            w.num("dots", c.dots);
        }
        if c.staff_move != 0 {
            w.num("staffMove", c.staff_move);
        }
        w.text("durationType", c.dur_type);
        if let Some(d) = c.duration {
            w.num("duration", d);
        }
        w.close();
        return;
    }
    w.open("Chord");
    if let Some(b) = c.beam {
        w.text("BeamMode", b);
    }
    if c.dots > 0 {
        w.num("dots", c.dots);
    }
    if c.staff_move != 0 {
        w.num("staffMove", c.staff_move);
    }
    w.text("durationType", c.dur_type);
    if let Some(d) = c.duration {
        w.num("duration", d);
    }
    if let Some(s) = c.stem {
        w.text("StemDirection", s);
    }
    for l in &c.lyrics {
        w.open("Lyrics");
        if let Some(s) = l.syllabic {
            w.text("syllabic", s);
        }
        if l.no > 0 {
            w.num("no", l.no);
        }
        if l.above {
            w.text("placement", "above");
        }
        if let Some(t) = l.ticks {
            w.num("ticks_f", t);
        }
        w.text("text", &l.text);
        w.close();
    }
    for s in &c.spans {
        spanner(w, s);
    }
    if let Some((marker, _, _)) = c.grace {
        w.empty(marker, &[]);
    }
    for a in &c.artics {
        w.open("Articulation");
        w.text("subtype", a);
        w.close();
    }
    for o in &c.ornaments {
        w.open("Ornament");
        w.text("subtype", o);
        w.close();
    }
    for n in &c.notes {
        note(w, n);
    }
    if let Some((sub, span)) = c.arpeggio {
        w.open("Arpeggio");
        w.num("subtype", sub);
        if let Some(s) = span.filter(|s| *s > 1) {
            w.num("span", s);
        }
        w.close();
    }
    if let Some((two, sub)) = c.tremolo {
        w.open(if two {
            "TremoloTwoChord"
        } else {
            "TremoloSingleChord"
        });
        w.text("subtype", sub);
        w.close();
    }
    for cl in &c.chordlines {
        w.open("ChordLine");
        w.num("subtype", cl);
        w.close();
    }
    let parens: Vec<usize> = (0..c.notes.len()).filter(|i| c.notes[*i].parens).collect();
    if !parens.is_empty() {
        w.open("NoteParenGroup");
        w.open("Notes");
        for i in parens {
            w.num("NoteIdx", i);
        }
        w.close();
        w.close();
    }
    w.close();
}

fn text_el(w: &mut W, tag: &'static str, markup: &str, below: bool) {
    w.open(tag);
    if below {
        w.text("placement", "below");
    }
    w.raw_text("text", markup);
    w.close();
}

fn element(w: &mut W, out: &Out, e: &El) {
    match &e.kind {
        ElKind::Clef {
            ty,
            header,
            visible,
        } => {
            w.open("Clef");
            w.text("concertClefType", ty);
            w.text("transposingClefType", ty);
            if *header {
                w.num("isHeader", 1);
            }
            if !visible {
                w.num("visible", 0);
            }
            w.close();
        }
        ElKind::KeySig {
            concert,
            actual,
            mode,
        } => {
            w.open("KeySig");
            w.num("concertKey", concert);
            if let Some(a) = actual {
                w.num("actualKey", a);
            }
            if let Some(m) = mode {
                w.text("mode", m);
            }
            w.close();
        }
        ElKind::TimeSig {
            n,
            d,
            symbol,
            visible,
        } => {
            w.open("TimeSig");
            if *symbol != 0 {
                w.num("subtype", symbol);
            }
            w.num("sigN", n);
            w.num("sigD", d);
            if !visible {
                w.num("visible", 0);
            }
            w.close();
        }
        ElKind::InstrumentChange(i, text) => {
            w.open("InstrumentChange");
            instrument(w, i);
            w.num("visible", 0);
            w.text("text", text);
            w.close();
        }
        ElKind::Tempo {
            tempo,
            text,
            follow,
            visible,
        } => {
            w.open("Tempo");
            w.text("tempo", &format!("{tempo}"));
            if *follow {
                w.num("followText", 1);
            }
            if !visible {
                w.num("visible", 0);
            }
            if !text.is_empty() {
                w.raw_text("text", text);
            }
            w.close();
        }
        ElKind::Text { tag, text, below } => text_el(w, tag, text, *below),
        ElKind::PlayTech { kind, text, below } => {
            w.open("PlayTechAnnotation");
            w.text("playTechType", kind);
            if *below {
                w.text("placement", "below");
            }
            w.raw_text("text", text);
            w.close();
        }
        ElKind::Dynamic {
            subtype,
            text,
            velocity,
            above,
        } => {
            w.open("Dynamic");
            w.text("subtype", subtype);
            if let Some(v) = velocity {
                w.num("velocity", v);
            }
            if *above {
                w.text("direction", "up");
            }
            if let Some(t) = text {
                w.raw_text("text", t);
            }
            w.close();
        }
        ElKind::Harmony {
            root,
            name,
            bass,
            visible,
        } => {
            w.open("Harmony");
            w.open("harmonyInfo");
            if let Some(n) = name {
                w.text("name", n);
            }
            if let Some(r) = root {
                w.num("root", r);
            }
            if let Some(b) = bass {
                w.num("bass", b);
            }
            w.close();
            if !visible {
                w.num("visible", 0);
            }
            w.close();
        }
        ElKind::Figured { ticks, items } => {
            w.open("FiguredBass");
            w.num("ticks", ticks);
            for i in items {
                w.open("FiguredBassItem");
                w.empty(
                    "brackets",
                    &[
                        ("b0", "0"),
                        ("b1", "0"),
                        ("b2", "0"),
                        ("b3", "0"),
                        ("b4", "0"),
                    ],
                );
                if let Some(p) = i.prefix {
                    w.num("prefix", p);
                }
                if let Some(d) = &i.digit {
                    w.text("digit", d);
                }
                if let Some(s) = i.suffix {
                    w.num("suffix", s);
                }
                w.close();
            }
            w.close();
        }
        ElKind::Span(s) => spanner(w, s),
        ElKind::Chord(id) => {
            let c = &out.chords[*id];
            if let Some(f) = c.fermata {
                w.open("Fermata");
                w.text("subtype", f);
                w.close();
            }
            // Graces before the principal note in their order, then its after-graces last to
            // first: MuseScore stores after-graces reversed (its import of `e''32 fs''32`
            // writes fs'' then e'') and reads them back that way.
            let after = |g: &usize| out.chords[*g].grace.is_some_and(|x| x.2);
            for g in c.graces.iter().filter(|g| !after(g)) {
                chord(w, out, *g);
            }
            for g in c.graces.iter().rev().filter(|g| after(g)) {
                chord(w, out, *g);
            }
            if let Some(t) = &c.tuplet {
                w.open("Tuplet");
                w.num("normalNotes", t.normal);
                w.num("actualNotes", t.actual);
                w.text("baseNote", t.base);
                if !t.visible {
                    w.num("visible", 0);
                }
                w.close();
            }
            chord(w, out, *id);
            if c.tuplet_end {
                w.empty("endTuplet", &[]);
            }
            if let Some(b) = c.breath {
                w.open("Breath");
                w.text("symbol", b);
                w.close();
            }
        }
        ElKind::MeasureRepeat { n, dur } => {
            w.open("MeasureRepeat");
            w.num("subtype", n);
            w.text("durationType", "measure");
            w.num("duration", dur);
            w.close();
        }
        ElKind::BarLine(sub) => {
            w.open("BarLine");
            if let Some(s) = sub {
                w.text("subtype", s);
            }
            w.close();
        }
    }
}

/// The length an element takes on the voice's timeline.
fn advance(out: &Out, e: &El) -> Frac {
    match &e.kind {
        ElKind::Chord(id) => out.chords[*id].actual,
        ElKind::MeasureRepeat { dur, .. } => *dur,
        _ => Frac::ZERO,
    }
}

fn measure(w: &mut W, out: &Out, m: &OutMeasure, starts: &HashSet<Frac>) -> R<()> {
    match m.len {
        Some(l) => w.open_with("Measure", &[("len", &l.to_string())]),
        None => w.open("Measure"),
    }
    if m.irregular {
        w.num("irregular", 1);
    }
    if m.break_mm_rest {
        w.num("breakMultiMeasureRest", 1);
    }
    if m.start_repeat {
        w.empty("startRepeat", &[]);
    }
    if let Some(n) = m.end_repeat {
        w.num("endRepeat", n);
    }
    if let Some(b) = m.layout_break {
        w.open("LayoutBreak");
        w.text("subtype", b);
        w.close();
    }
    for mk in &m.markers {
        w.open("Marker");
        w.text(
            "style",
            if mk.right {
                "repeat_right"
            } else {
                "repeat_left"
            },
        );
        w.raw_text("text", &mk.text);
        w.text("label", &mk.label);
        w.text("markerType", mk.kind);
        if !mk.visible {
            w.num("visible", 0);
        }
        w.close();
    }
    for j in &m.jumps {
        w.open("Jump");
        w.text("style", "repeat_right");
        w.raw_text("text", &j.text);
        w.text("jumpTo", &j.jump_to);
        w.text("playUntil", &j.play_until);
        w.text("continueAt", &j.continue_at);
        w.close();
    }
    if let Some(n) = m.repeat_count {
        w.num("measureRepeatCount", n);
    }
    let last = (0..4).rev().find(|v| !m.voices[*v].is_empty()).unwrap_or(0);
    for v in 0..=last {
        w.open("voice");
        let mut cursor = Frac::ZERO;
        for e in &m.voices[v] {
            if e.tick != cursor {
                w.open("location");
                w.num("fractions", e.tick.sub(cursor)?);
                // Figures under a held note are located without it, as MuseScore writes them.
                if !starts.contains(&e.tick) && !matches!(e.kind, ElKind::Figured { .. }) {
                    w.num("timeTick", 1);
                }
                w.close();
                cursor = e.tick;
            }
            element(w, out, e);
            cursor = cursor.add(advance(out, e))?;
        }
        w.close();
    }
    w.close();
    Ok(())
}

fn vbox(w: &mut W, texts: &[VText]) {
    let lines: usize = texts.iter().map(|t| t.text.split("<br/>").count()).sum();
    let height = 10.0 + 2.5 * lines.saturating_sub(2) as f64;
    w.open("VBox");
    w.text("height", &format!("{height}"));
    for t in texts {
        w.open("Text");
        w.text("style", t.style);
        if t.left {
            w.text("align", "left,top");
        }
        let markup = match &t.size {
            Some(s) => format!("<font size=\"{}\"/>{}", escape(s), t.text),
            None => t.text.clone(),
        };
        w.raw_text("text", &markup);
        w.close();
    }
    w.close();
}

pub fn mscx(out: &Out) -> R<String> {
    let mut w = W::new();
    w.open_with("museScore", &[("version", FORMAT_VERSION)]);
    w.open("Score");
    w.num("Division", 480);
    for (k, v) in &out.meta {
        w.text_with("metaTag", &[("name", k)], v);
    }
    for (i, p) in out.parts.iter().enumerate() {
        w.open_with("Part", &[("id", &(i + 1).to_string())]);
        for s in &p.staves {
            w.open("Staff");
            w.open_with(
                "StaffType",
                &[("group", if s.drum { "percussion" } else { "pitched" })],
            );
            w.text("name", if s.drum { "perc5Line" } else { "stdNormal" });
            if s.lines != 5 {
                w.num("lines", s.lines);
            }
            if s.drum || s.rhythmic {
                w.num("keysig", 0);
            }
            w.close();
            for (ty, span, col) in &s.brackets {
                w.empty(
                    "bracket",
                    &[
                        ("type", &ty.to_string()),
                        ("span", &span.to_string()),
                        ("col", &col.to_string()),
                    ],
                );
            }
            if s.bar_line_span {
                w.num("barLineSpan", 1);
            }
            w.close();
        }
        w.text("trackName", &p.track_name);
        instrument(&mut w, &p.instrument);
        w.close();
    }
    let measures = out.staves.first().map_or(0, Vec::len);
    let mut starts: Vec<HashSet<Frac>> = vec![HashSet::new(); measures];
    for st in &out.staves {
        for (mi, m) in st.iter().enumerate() {
            for v in &m.voices {
                for e in v {
                    if matches!(e.kind, ElKind::Chord(_) | ElKind::MeasureRepeat { .. }) {
                        starts[mi].insert(e.tick);
                    }
                }
            }
        }
    }
    for (si, st) in out.staves.iter().enumerate() {
        w.open_with("Staff", &[("id", &(si + 1).to_string())]);
        if si == 0 && !out.vbox.is_empty() {
            vbox(&mut w, &out.vbox);
        }
        for (mi, m) in st.iter().enumerate() {
            measure(&mut w, out, m, &starts[mi])?;
        }
        w.close();
    }
    w.close();
    w.close();
    Ok(w.finish())
}
