\version "2.24.0"
\language "english"
% rit. over two bars, then a tempo.
\score {
  \new Staff \with { midiInstrument = "flute" } {
    \tempo 4 = 120 c''4 d'' e'' f'' | g''4^"rit." f'' e'' d'' | c''4 d'' e'' f'' |
    g''4^\markup { \italic "a tempo" } f'' e'' d'' | c''1 |
  }
  \layout { }
  \midi { }
}
