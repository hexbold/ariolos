\version "2.26.0"
\language "english"

\header { title = "Combine Groups" tagline = ##f }

% Groups around pairs: flutes that are a group of their own (refused: the name would print twice), oboes split by a bracket (refused), horns and trumpets inside one brass bracket (both pair).

fla.1 = { c''2 e''2 }
flb.1 = { c''2 c''2 }
oba.1 = { g'1 }
obb.1 = { e'1 }
hna.1 = { c''2 d''2 }
hnb.1 = { g'2 b'2 }
tpa.1 = { e''2 f''2 }
tpb.1 = { c''2 d''2 }

fla.2 = { d''1 }
flb.2 = { b'1 }
oba.2 = { f'1 }
obb.2 = { d'1 }
hna.2 = { c''1 }
hnb.2 = { c''1 }
tpa.2 = { e''1 }
tpb.2 = { c''1 }

fluteOne = {
  \clef treble \key c \major \time 4/4
  \fla.1 | \fla.2 | \bar "|."
}
fluteTwo = {
  \clef treble \key c \major \time 4/4
  \flb.1 | \flb.2 | \bar "|."
}
oboeOne = {
  \clef treble \key c \major \time 4/4
  \oba.1 | \oba.2 | \bar "|."
}
oboeTwo = {
  \clef treble \key c \major \time 4/4
  \obb.1 | \obb.2 | \bar "|."
}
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

\score {
  <<
    \new StaffGroup \with { instrumentName = "Flutes" shortInstrumentName = "Fl." } <<
      \new Staff \with { instrumentName = "Flute 1" shortInstrumentName = "Fl. 1" midiInstrument = "flute" } \fluteOne
      \new Staff \with { instrumentName = "Flute 2" shortInstrumentName = "Fl. 2" midiInstrument = "flute" } \fluteTwo
    >>
    \new StaffGroup <<
      \new Staff \with { instrumentName = "Oboe 1" shortInstrumentName = "Ob. 1" midiInstrument = "oboe" } \oboeOne
    >>
    \new Staff \with { instrumentName = "Oboe 2" shortInstrumentName = "Ob. 2" midiInstrument = "oboe" } \oboeTwo
    \new StaffGroup \with { instrumentName = "Brass" shortInstrumentName = "Br." } <<
      \new Staff \with { instrumentName = "Horn 1" shortInstrumentName = "Hn. 1" midiInstrument = "french horn" } \hornOne
      \new Staff \with { instrumentName = "Horn 2" shortInstrumentName = "Hn. 2" midiInstrument = "french horn" } \hornTwo
      \new Staff \with { instrumentName = "Trumpet 1" shortInstrumentName = "Tpt. 1" midiInstrument = "trumpet" } \trumpetOne
      \new Staff \with { instrumentName = "Trumpet 2" shortInstrumentName = "Tpt. 2" midiInstrument = "trumpet" } \trumpetTwo
    >>
  >>
  \layout {}
  \midi {}
}
