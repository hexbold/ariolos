\version "2.24.0"
\language "english"
% accel. to a written tempo, then a rit. with a metronome value, then Tempo I.
\score {
  \new Staff \with { midiInstrument = "clarinet" } {
    \tempo 4 = 80 c''4 d'' e'' f'' | g''4_\markup { \italic "accel." } f'' e'' d'' | c''4 d'' e'' f'' |
    \tempo 4 = 120 g''4 f'' e'' d'' | \tempo "poco rit." 4 = 90 c''4 d'' e'' f'' | g''1 |
    \tempo "Tempo I" c''1 |
  }
  \layout { }
  \midi { }
}
