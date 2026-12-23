\version "2.26.0"
\language "english"

\header { title = "Ties Of Crossed Chords" tagline = ##f }

% Two voices on one staff, the first (stems up) below the second, a second apart, where one
% of them is a chord whose only tied head faces the other voice. The two ties take the sides of
% a chord's ties, so that head's tie runs between the heads of its chord, at the head's
% height; where the other voice's head stands beside it there, the tie starts after that head
% (bars 1, 2, 4) or ends before it (bar 3), and never runs through it. Bar 2 in quarters, bar 4
% tied over the bar line. Bars 6 and 7: a third apart, and the tied head in the first voice's
% chord: nothing stands beside the tie. Bars 8 to 14 repeat 1 to 7.

up.1 = { bf'2~ bf'2 }
lo.1 = { <c''~ e''>2 <c'' e''>2 }

up.2 = { <g' bf'~>4 <g' bf'>4 <g' bf'~>4 <g' bf'>4 }
lo.2 = { <c''~ e''>4 <c'' e''>4 <c''~ e''>4 <c'' e''>4 }

up.3 = { <g' c''~>2 <g' c''>2 }
lo.3 = { <d''~ f''>2 <d'' f''>2 }

up.4 = { <g' bf'>2 <g' bf'~>2 }
lo.4 = { <c'' e''>2 <c''~ e''>2 }

up.5 = { <g' bf'>2 r2 }
lo.5 = { <c'' e''>2 r2 }

up.6 = { a'2~ a'2 }
lo.6 = { <c''~ e''>2 <c'' e''>2 }

up.7 = { <g' bf'~>2 <g' bf'>2 }
lo.7 = { c''2~ c''2 }

up.8 = { bf'2~ bf'2 }
lo.8 = { <c''~ e''>2 <c'' e''>2 }

up.9 = { <g' bf'~>4 <g' bf'>4 <g' bf'~>4 <g' bf'>4 }
lo.9 = { <c''~ e''>4 <c'' e''>4 <c''~ e''>4 <c'' e''>4 }

up.10 = { <g' c''~>2 <g' c''>2 }
lo.10 = { <d''~ f''>2 <d'' f''>2 }

up.11 = { <g' bf'>2 <g' bf'~>2 }
lo.11 = { <c'' e''>2 <c''~ e''>2 }

up.12 = { <g' bf'>2 r2 }
lo.12 = { <c'' e''>2 r2 }

up.13 = { a'2~ a'2 }
lo.13 = { <c''~ e''>2 <c'' e''>2 }

up.14 = { <g' bf'~>2 <g' bf'>2 }
lo.14 = { c''2~ c''2 }

upPart = {
  \voiceOne \clef treble \key c \major \time 4/4
  \up.1 | \up.2 | \up.3 | \up.4 | \up.5 | \up.6 | \up.7 | \up.8 | \up.9 | \up.10 | \up.11 | \up.12 | \up.13 | \up.14 | \bar "|."
}
loPart = {
  \voiceTwo \clef treble \key c \major \time 4/4
  \lo.1 | \lo.2 | \lo.3 | \lo.4 | \lo.5 | \lo.6 | \lo.7 | \lo.8 | \lo.9 | \lo.10 | \lo.11 | \lo.12 | \lo.13 | \lo.14 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "oboe" } <<
    \new Voice = "upPart" \upPart
    \new Voice = "loPart" \loPart
  >>
  \layout {}
  \midi {}
}
