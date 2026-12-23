\version "2.26.0"
\language "english"

\header { title = "Combine Ineligible" tagline = ##f }

% Pairs that stay on two staves: bassoons whose clefs part (the second goes to tenor clef), horns where the first splits into two voices, violins (strings never pair); the trumpets pair and the third trumpet stays alone.

bna.1 = { c2 e2 }
bnb.1 = { a,2 c2 }
hna.1 = { c''1 }
hnb.1 = { g'1 }
tpa.1 = { e''1 }
tpb.1 = { c''1 }
tpc.1 = { g'1 }
vna.1 = { g'4 a'4 b'4 c''4 }
vnb.1 = { g'4 a'4 b'4 c''4 }

bna.2 = { f2 a2 }
bnb.2 = { \clef tenor c'2 d'2 }
hna.2 = { << { e''2 f''2 } \\ { c''2 d''2 } >> }
hnb.2 = { a'1 }
tpa.2 = { f''2 e''2 }
tpb.2 = { f''2 e''2 }
tpc.2 = { a'1 }
vna.2 = { d''2 b'2 }
vnb.2 = { d''2 b'2 }

bna.3 = { g1 }
bnb.3 = { e'1 }
hna.3 = { e''1 }
hnb.3 = { g'1 }
tpa.3 = { g''1 }
tpb.3 = { e''1 }
tpc.3 = { c''1 }
vna.3 = { c''1 }
vnb.3 = { c''1 }

bassoonOne = {
  \clef bass \key c \major \time 4/4
  \bna.1 | \bna.2 | \bna.3 | \bar "|."
}
bassoonTwo = {
  \clef bass \key c \major \time 4/4
  \bnb.1 | \bnb.2 | \bnb.3 | \bar "|."
}
hornOne = {
  \clef treble \key c \major \time 4/4
  \hna.1 | \hna.2 | \hna.3 | \bar "|."
}
hornTwo = {
  \clef treble \key c \major \time 4/4
  \hnb.1 | \hnb.2 | \hnb.3 | \bar "|."
}
trumpetOne = {
  \clef treble \key c \major \time 4/4
  \tpa.1 | \tpa.2 | \tpa.3 | \bar "|."
}
trumpetTwo = {
  \clef treble \key c \major \time 4/4
  \tpb.1 | \tpb.2 | \tpb.3 | \bar "|."
}
trumpetThree = {
  \clef treble \key c \major \time 4/4
  \tpc.1 | \tpc.2 | \tpc.3 | \bar "|."
}
violinOne = {
  \clef treble \key c \major \time 4/4
  \vna.1 | \vna.2 | \vna.3 | \bar "|."
}
violinTwo = {
  \clef treble \key c \major \time 4/4
  \vnb.1 | \vnb.2 | \vnb.3 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Bassoon 1" shortInstrumentName = "Bn. 1" midiInstrument = "bassoon" } \bassoonOne
    \new Staff \with { instrumentName = "Bassoon 2" shortInstrumentName = "Bn. 2" midiInstrument = "bassoon" } \bassoonTwo
    \new StaffGroup <<
      \new Staff \with { instrumentName = "Horn 1" shortInstrumentName = "Hn. 1" midiInstrument = "french horn" } \hornOne
      \new Staff \with { instrumentName = "Horn 2" shortInstrumentName = "Hn. 2" midiInstrument = "french horn" } \hornTwo
      \new Staff \with { instrumentName = "Trumpet 1" shortInstrumentName = "Tpt. 1" midiInstrument = "trumpet" } \trumpetOne
      \new Staff \with { instrumentName = "Trumpet 2" shortInstrumentName = "Tpt. 2" midiInstrument = "trumpet" } \trumpetTwo
      \new Staff \with { instrumentName = "Trumpet 3" shortInstrumentName = "Tpt. 3" midiInstrument = "trumpet" } \trumpetThree
    >>
    \new StaffGroup <<
      \new Staff \with { instrumentName = "Violin I" shortInstrumentName = "Vln. I" midiInstrument = "violin" } \violinOne
      \new Staff \with { instrumentName = "Violin II" shortInstrumentName = "Vln. II" midiInstrument = "violin" } \violinTwo
    >>
  >>
  \layout {}
  \midi {}
}
