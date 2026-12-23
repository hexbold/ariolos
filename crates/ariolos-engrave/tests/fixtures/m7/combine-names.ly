\version "2.26.0"
\language "english"

\header { title = "Combine Names" tagline = ##f }

% Names of combined staves: horns in F (Horns in F 1.2, Hn. 1.2), trumpets in roman numerals (Trumpets I.II), clarinets in A with unequal short names (Cl. 1, Bcl.), German violins that never pair.

hna.1 = { c''2 e''2 }
hnb.1 = { g'2 c''2 }
tpa.1 = { e''1 }
tpb.1 = { c''1 }
cla.1 = { g''1 }
clb.1 = { e''1 }
vna.1 = { e''2 g''2 }
vnb.1 = { c''2 e''2 }

hna.2 = { d''1 }
hnb.2 = { d''1 }
tpa.2 = { d''1 }
tpb.2 = { b'1 }
cla.2 = { f''1 }
clb.2 = { d''1 }
vna.2 = { f''1 }
vnb.2 = { d''1 }

hornOne = {
  \clef treble \key c \major \time 4/4
  \hna.1 | \hna.2 | \bar "|."
}
hornTwo = {
  \clef treble \key c \major \time 4/4
  \hnb.1 | \hnb.2 | \bar "|."
}
trumpetOne = {
  \clef treble \key c \major \time 4/4
  \tpa.1 | \tpa.2 | \bar "|."
}
trumpetTwo = {
  \clef treble \key c \major \time 4/4
  \tpb.1 | \tpb.2 | \bar "|."
}
clarinetOne = {
  \clef treble \key c \major \time 4/4
  \cla.1 | \cla.2 | \bar "|."
}
clarinetTwo = {
  \clef treble \key c \major \time 4/4
  \clb.1 | \clb.2 | \bar "|."
}
violinOne = {
  \clef treble \key c \major \time 4/4
  \vna.1 | \vna.2 | \bar "|."
}
violinTwo = {
  \clef treble \key c \major \time 4/4
  \vnb.1 | \vnb.2 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Horn in F 1" shortInstrumentName = "Hn. 1" midiInstrument = "french horn" } \hornOne
    \new Staff \with { instrumentName = "Horn in F 2" shortInstrumentName = "Hn. 2" midiInstrument = "french horn" } \hornTwo
    \new Staff \with { instrumentName = "Trumpet I" shortInstrumentName = "Tpt. I" midiInstrument = "trumpet" } \trumpetOne
    \new Staff \with { instrumentName = "Trumpet II" shortInstrumentName = "Tpt. II" midiInstrument = "trumpet" } \trumpetTwo
    \new Staff \with { instrumentName = "Clarinet in A 1" shortInstrumentName = "Cl. 1" midiInstrument = "clarinet" } \clarinetOne
    \new Staff \with { instrumentName = "Clarinet in A 2" shortInstrumentName = "Bcl." midiInstrument = "clarinet" } \clarinetTwo
    \new Staff \with { instrumentName = "Violinen I" shortInstrumentName = "Vl. I" midiInstrument = "violin" } \violinOne
    \new Staff \with { instrumentName = "Violinen II" shortInstrumentName = "Vl. II" midiInstrument = "violin" } \violinTwo
  >>
  \layout {}
  \midi {}
}
