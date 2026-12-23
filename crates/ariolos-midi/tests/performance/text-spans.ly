\version "2.24.0"
\language "english"
% cresc. and rit. written as text spans (dashed lines), then a tempo.
\score {
  \new Staff \with { midiInstrument = "flute" } {
    \tempo 4 = 120
    \override TextSpanner.bound-details.left.text = "cresc."
    c''1\p\startTextSpan | c''2 d''2\stopTextSpan\f |
    \override TextSpanner.bound-details.left.text = \markup { \italic "rit." }
    e''4\startTextSpan f'' g'' a'' | g''4 f'' e'' d'' | c''1\stopTextSpan |
    c''4^"a tempo" d'' e'' f'' |
  }
  \layout { }
  \midi { }
}
