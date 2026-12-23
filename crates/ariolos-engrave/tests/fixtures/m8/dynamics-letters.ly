\version "2.26.0"
\language "english"
\header { title = "Letter dynamics" tagline = ##f }
% The dynamics SMuFL has no glyph for, set letter by letter: sp, spp, sff, also before a hairpin.
mel.1 = { c''4\sp d''4\spp e''4\sff r4 }
mel.2 = { c''2\sff\> d''2\p }
mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}
\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
