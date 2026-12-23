\version "2.26.0"
\language "english"

\header { title = "A Dotted Chord Beside A Crossed Note" tagline = ##f }

% The upper voice (stems up) lies below the lower voice's dotted chord and moves right of it.
% Bar 1: the upper note has no dot. Bar 2: it has its own dot.

up.1 = { f'4            g'8   a'8    f'4          g'8   a'8   }
lo.1 = { <g' b' d''>4.        c''8   <a' c''>4.         b'8   }
up.2 = { f'4.                 g'8    e'2                      }
lo.2 = { <g' b' d''>4.        c''8   <f' a' c''>2             }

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
