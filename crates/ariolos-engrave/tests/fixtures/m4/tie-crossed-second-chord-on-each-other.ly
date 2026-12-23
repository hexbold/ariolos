\version "2.26.0"
\language "english"

\header { title = "Ties Of Crossed Voices A Second From A Chord On Each Other" tagline = ##f }

% Crossed voices, both tied, a chord a second from the other voice's note or chord. The two
% voices' ties part, the lower heads' down and the upper heads' up, so none lies on another or
% runs through a head. Bar 1: the chord below. Bar 2: the chord above. Bar 3: both voices
% chords. Bar 4: bar 1's staff positions in the bass clef.

up.1 = { <g' b'>2~ <g' b'>2 }
lo.1 = { c''2~     c''2 }

up.2 = { a'2~        a'2 }
lo.2 = { <bf' d''>2~ <bf' d''>2 }

up.3 = { <e' c''>2~  <e' c''>2 }
lo.3 = { <d'' f''>2~ <d'' f''>2 }

up.4 = { <b, d>2~ <b, d>2 }
lo.4 = { e2~      e2 }

upPart = {
  \voiceOne \clef treble \key c \major \time 4/4
  \up.1 | \up.2 | \up.3 | \clef bass \up.4 | \bar "|."
}
loPart = {
  \voiceTwo \clef treble \key c \major \time 4/4
  \lo.1 | \lo.2 | \lo.3 | \clef bass \lo.4 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "oboe" } <<
    \new Voice = "upPart" \upPart
    \new Voice = "loPart" \loPart
  >>
  \layout {}
  \midi {}
}
