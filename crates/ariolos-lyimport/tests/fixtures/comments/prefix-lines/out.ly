\version "2.26.0"
\language "english"

\header {
  title = "T"
  tagline = ##f
}

% Bar 1 of each part, measure order.
% Theme enters
% [fl] Tutti: melody an octave above (glittering descant)
% [vln] Tutti
rec.1 = { c''1  }
fl.1  = { c'''1 }
vln.1 = { c''1  }

rec.2 = { d''1  }
fl.2  = { d'''1 }
vln.2 = { d''1  }

recPart = { \clef treble \key c \major \time 4/4 \rec.1 | \rec.2 | }

flPart = { \clef treble \key c \major \time 4/4 \fl.1 | \fl.2 | }

vlnPart = { \clef treble \key c \major \time 4/4 \vln.1 | \vln.2 | }

\score {
  <<
    \new Staff \with { midiInstrument = "recorder" } \recPart
    \new Staff \with { midiInstrument = "flute" } \flPart
    \new Staff \with { midiInstrument = "violin" } \vlnPart
  >>
  \layout {}
  \midi {}
}
