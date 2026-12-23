\version "2.26.0"
\language "english"

\header { title = "Combine Tuplets" tagline = ##f }

% Two flutes: an equal triplet (a2, one bracket), a triplet against straight eighths, quarter triplets against a half-and-quarter triplet (never cut inside), a solo triplet with rests, a2.

fla.1 = { \tuplet 3/2 { c''8 d''8 e''8 } f''4 g''2 }
flb.1 = { \tuplet 3/2 { c''8 d''8 e''8 } f''4 g''2 }

fla.2 = { \tuplet 3/2 { g''8 f''8 e''8 } d''4 c''2 }
flb.2 = { e''8 d''8 c''4 b'2 }

fla.3 = { \tuplet 3/2 { c''4 d''4 e''4 } f''2 }
flb.3 = { \tuplet 3/2 { c''2 e''4 } f''2 }

fla.4 = { \tuplet 3/2 { e''4 r4 e''4 } r2 }
flb.4 = { R1 }

fla.5 = { c''1 }
flb.5 = { c''1 }

fluteOne = {
  \clef treble \key c \major \time 4/4
  \fla.1 | \fla.2 | \fla.3 | \fla.4 | \fla.5 | \bar "|."
}
fluteTwo = {
  \clef treble \key c \major \time 4/4
  \flb.1 | \flb.2 | \flb.3 | \flb.4 | \flb.5 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Flute 1" shortInstrumentName = "Fl. 1" midiInstrument = "flute" } \fluteOne
    \new Staff \with { instrumentName = "Flute 2" shortInstrumentName = "Fl. 2" midiInstrument = "flute" } \fluteTwo
  >>
  \layout {}
  \midi {}
}
