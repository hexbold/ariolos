\version "2.26.0"
\language "english"

\header { title = "A Chain Of Ties In Crossed Voices" tagline = ##f }

% Crossed voices, a chain of ties of one voice under a long tie of the other: every tie of the
% chain curves down, away from the other voice's tie that sounds with it.

% Two voices on one staff, the first (stems up) below the second.
% Bar 2: every tie shares a moment with the other voice's, so the chain stays below.

up.1 = { bf'4~ bf'4~ bf'4 r4 }
lo.1 = { d''2~        d''4 r4 }

up.2 = { bf'2~      bf'4~ bf'4 }
lo.2 = { d''4~ d''2~      d''4 }

upPart = {
  \voiceOne \clef treble \key c \major \time 4/4
  \up.1 | \up.2 | \bar "|."
}
loPart = {
  \voiceTwo \clef treble \key c \major \time 4/4
  \lo.1 | \lo.2 | \bar "|."
}

\score {
  \new Staff \with { instrumentName = "Oboes" midiInstrument = "oboe" } <<
    \new Voice = "upPart" \upPart
    \new Voice = "loPart" \loPart
  >>
  \layout {}
  \midi {}
}
