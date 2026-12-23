\version "2.26.0"
\language "english"

\header { title = "Crossed Voices, Both Beamed" tagline = ##f }

% The up-stem voice runs below the down-stem voice. Each beam must clear
% the other voice's heads and signs, including changes between its stems.

up.1 = { c'8    e'8    g'8    b'8    c'8    d'8    e'8    f'8    }
lo.1 = { cs''8  b'8    as'8   gs'8   fs''8  es''8  ds''8  cs''8  }
up.2 = { d'8    f'8    a'8    c''8   e'8    g'8    b'8    d''8   }
lo.2 = { bf'8   cs''8  ds''8  fs''8  af'8   bf'8   cs''8  ef''8  }

upPart = {
  \voiceOne \clef treble \key c \major \time 4/4
  \up.1 | \up.2 | \bar "|."
}
loPart = {
  \voiceTwo \clef treble \key c \major \time 4/4
  \lo.1 | \lo.2 | \bar "|."
}

\score {
  \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } << \new Voice = "upPart" \upPart \new Voice = "loPart" \loPart >>
  \layout {}
  \midi {}
}
