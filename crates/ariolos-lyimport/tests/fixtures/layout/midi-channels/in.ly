\version "2.26.0"
\language "english"

\header {
  title = "Shared Channels"
  tagline = ##f
}

% LilyPond plays the two violin staves on one channel; their unison g'' in bar 2 sounds as one
% note there.

vlnA.1 = { e''4 d''4 c''2 }
vlnB.1 = { c''4 b'4 g'2 }
vla.1 = { g'4 g'4 e'2 }

vlnA.2 = { g''1 }
vlnB.2 = { g''1 }
vla.2 = { c'1 }

violinOne = { \clef treble \key c \major \time 4/4 \vlnA.1 | \vlnA.2 | \bar "|." }
violinTwo = { \clef treble \key c \major \time 4/4 \vlnB.1 | \vlnB.2 | \bar "|." }
viola = { \clef alto \key c \major \time 4/4 \vla.1 | \vla.2 | \bar "|." }

\score {
  \new StaffGroup <<
    \new Staff \with { instrumentName = "Violin I" shortInstrumentName = "Vln. I" midiInstrument = "violin" } \violinOne
    \new Staff \with { instrumentName = "Violin II" shortInstrumentName = "Vln. II" midiInstrument = "violin" } \violinTwo
    \new Staff \with { instrumentName = "Viola" shortInstrumentName = "Vla." midiInstrument = "viola" } \viola
  >>
  \layout {}
  \midi {
    \context {
      \Score
      % one channel per instrument
      midiChannelMapping = #'instrument
    }
  }
}
