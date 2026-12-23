\version "2.26.0"
\language "english"

\header { title = "Ties Of Crossed Voices A Second From A Chord" tagline = ##f }

% Two voices on one staff, both tied, crossed: the first (stems up) ties a chord whose upper
% head stands a second below the second voice's note. The chord's upper tie arches over the
% heads; its lower tie runs between them, in another space than the second voice's tie. Moved
% past the stems, no two ties lie on each other, so each moves past the other voice's stem
% beside its head and none runs through the other voice's head (ties-final-1).
% Bar 1: halves. Bar 2: quarters, twice. Bar 3: a chord of a third. Bar 4: a chord of a
% sixth (only its upper tie curves towards the other voice's). Bars 5 and 6: tied over the
% bar line. Bar 7: the same in the bass clef.

up.1 = { <g' c''>2~ <g' c''>2 }
lo.1 = { d''2~      d''2 }

up.2 = { <g' c''>4~ <g' c''>4 <f' b'>4~ <f' b'>4 }
lo.2 = { d''4~      d''4      c''4~     c''4 }

up.3 = { <a' c''>2~ <a' c''>2 }
lo.3 = { d''2~      d''2 }

up.4 = { <e' c''>2~ <e' c''>2 }
lo.4 = { d''2~      d''2 }

up.5 = { g'2  <g' c''>2~ }
lo.5 = { b'2  d''2~ }

up.6 = { <g' c''>2 g'2 }
lo.6 = { d''2      b'2 }

up.7 = { <c e>2~ <c e>2 }
lo.7 = { f2~     f2 }

upPart = {
  \voiceOne \clef treble \key c \major \time 4/4
  \up.1 | \up.2 | \up.3 | \up.4 | \up.5 | \up.6 | \clef bass \up.7 | \bar "|."
}
loPart = {
  \voiceTwo \clef treble \key c \major \time 4/4
  \lo.1 | \lo.2 | \lo.3 | \lo.4 | \lo.5 | \lo.6 | \clef bass \lo.7 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "oboe" } <<
    \new Voice = "upPart" \upPart
    \new Voice = "loPart" \loPart
  >>
  \layout {}
  \midi {}
}
