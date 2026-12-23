\version "2.26.0"
\language "english"

\header { title = "Piano in a group" tagline = ##f }

% A piano staff and a grand staff inside a staff group, beside a flute.
fl.1 = { c'''1 }
up.1 = { <e'' g''>1 }
low.1 = { c1 }
hpa.1 = { c''2 e''2 }
hpb.1 = { c2 g2 }
fl.2 = { b''1 }
up.2 = { <d'' g''>1 }
low.2 = { g,1 }
hpa.2 = { d''1 }
hpb.2 = { g,1 }

flPart = { \clef treble \key c \major \time 4/4 \fl.1 | \fl.2 | \bar "|." }
upPart = { \clef treble \key c \major \time 4/4 \up.1 | \up.2 | \bar "|." }
lowPart = { \clef bass \key c \major \time 4/4 \low.1 | \low.2 | \bar "|." }
hpaPart = { \clef treble \key c \major \time 4/4 \hpa.1 | \hpa.2 | \bar "|." }
hpbPart = { \clef bass \key c \major \time 4/4 \hpb.1 | \hpb.2 | \bar "|." }

\score {
  \new StaffGroup <<
    \new Staff \with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } \flPart
    \new PianoStaff \with { instrumentName = "Piano" shortInstrumentName = "Pno." midiInstrument = "acoustic grand" } <<
      \new Staff \upPart
      \new Staff \lowPart
    >>
    \new GrandStaff \with { instrumentName = "Harp" shortInstrumentName = "Hp." midiInstrument = "orchestral harp" } <<
      \new Staff \hpaPart
      \new Staff \hpbPart
    >>
  >>
  \layout {}
  \midi {}
}
