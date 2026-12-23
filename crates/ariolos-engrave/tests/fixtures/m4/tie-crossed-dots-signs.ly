\version "2.26.0"
\language "english"

\header { title = "Ties Beside Dots And Signs" tagline = ##f }

% A tie that runs between the heads of its chord, where the other voice's ink stands beside
% its end. Bar 1: voices crossed a second apart (as in tie-crossed-chords.ly), the other voice
% dotted: the tie starts after that head and its dot. Bar 2: the other voice's chord prints a
% natural where the tie ends: the tie ends before the sign, and so does the tie of that
% chord's own lower head, which runs between its heads into the sign. Bar 3: bar 2 without
% the sign. Bar 4: voices not crossed, the second a second below and shifted right: the tie
% starts after that head and ends before the flat of its end, with room between. Bar 5: a tie
% between the heads of its chord into the sharp of the chord's upper head. Bars 6 to 10
% repeat 1 to 5.

up.1 = { bf'2.~ bf'4 }
lo.1 = { <c''~ e''>2 <c'' e''>2 }

up.2 = { <g' c''~>2 <g' c''>2 }
lo.2 = { <d''~ fs''>2 <d'' f''>2 }

up.3 = { <g' c''~>2 <g' c''>2 }
lo.3 = { <d''~ f''>2 <d'' f''>2 }

up.4 = { <c''~ e''>2 <c'' e''>2 }
lo.4 = { b'2 bf'2 }

up.5 = { <e''~ b''>2 <e'' as''>2 }
lo.5 = { c'1 }

up.6 = { bf'2.~ bf'4 }
lo.6 = { <c''~ e''>2 <c'' e''>2 }

up.7 = { <g' c''~>2 <g' c''>2 }
lo.7 = { <d''~ fs''>2 <d'' f''>2 }

up.8 = { <g' c''~>2 <g' c''>2 }
lo.8 = { <d''~ f''>2 <d'' f''>2 }

up.9 = { <c''~ e''>2 <c'' e''>2 }
lo.9 = { b'2 bf'2 }

up.10 = { <e''~ b''>2 <e'' as''>2 }
lo.10 = { c'1 }

upPart = {
  \voiceOne \clef treble \key c \major \time 4/4
  \up.1 | \up.2 | \up.3 | \up.4 | \up.5 | \up.6 | \up.7 | \up.8 | \up.9 | \up.10 | \bar "|."
}
loPart = {
  \voiceTwo \clef treble \key c \major \time 4/4
  \lo.1 | \lo.2 | \lo.3 | \lo.4 | \lo.5 | \lo.6 | \lo.7 | \lo.8 | \lo.9 | \lo.10 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "oboe" } <<
    \new Voice = "upPart" \upPart
    \new Voice = "loPart" \loPart
  >>
  \layout {}
  \midi {}
}
