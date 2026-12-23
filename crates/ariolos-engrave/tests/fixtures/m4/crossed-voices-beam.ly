\version "2.26.0"
\language "english"

\header { title = "Crossed Voices Under A Beam" tagline = ##f }

% The up-stem voice runs below the down-stem voice. Each beam must clear
% the other voice's heads and signs, including changes between its stems.

up.1 = { c'8    e'8    g'8    b'8    c'8    e'8    g'8    b'8    }
lo.1 = { a'4           cs''4         d''4          fs''4         }
up.2 = { b'8    g'8    e'8    c'8    d'8    f'8    a'8    c''8   }
lo.2 = { ds''4         bf'4          gs'4          ef''4         }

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
