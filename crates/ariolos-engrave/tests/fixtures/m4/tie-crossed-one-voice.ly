\version "2.26.0"
\language "english"

\header { title = "Ties Of Crossed Voices Where One Voice Ties" tagline = ##f }

% Two voices on one staff, the first (stems up) below the second, only one of them tied. On
% its voice's side the tie would curve into the other voice's head, so it takes the other
% side: the upper head of the crossed pair ties above, the lower one below
% (notation-recheck-3-4; both voices tied: tie-crossed-voices.ly). Bars 1 and 2: the upper
% head of a chord, a second apart, into the other voice's sign in bar 2. Bars 3 and 4: a
% single note over a held and a struck one. Bars 5 and 6: the lower voice ties, a single note
% and a chord's upper head. Bars 7 and 8: a third and a fifth apart. Bar 9: an octave apart,
% the tie keeps its voice's side. Bars 10 and 11: tied over the bar line. Bars 12 to 16: one
% voice ties every head of its chord (notation-recheck-4-2): all its ties take the other side
% and run between its heads; bar 15 the lower voice. Where the other voice's head stands
% beside the tied one, its stem too: the tie starts after it or ends before it
% (notation-recheck-4-3); the half of the bar 10 tie at a line end, which would move past
% that head too, keeps its path from its head (tie-crossed-line-end.ly).

up.1 = { a'2 a'2 }
lo.1 = { <b'~ d''>2 <b' d''>2 }

up.2 = { b'2 bf'2 }
lo.2 = { <c''~ e''>2 <c'' e''>2 }

up.3 = { b'1 }
lo.3 = { c''2~ c''2 }

up.4 = { b'2 b'2 }
lo.4 = { c''2~ c''2 }

up.5 = { b'2~ b'2 }
lo.5 = { c''2 c''2 }

up.6 = { <g' b'~>2 <g' b'>2 }
lo.6 = { c''2 c''2 }

up.7 = { a'2 a'2 }
lo.7 = { c''2~ c''2 }

up.8 = { f'2 f'2 }
lo.8 = { c''2~ c''2 }

up.9 = { c'2 c'2 }
lo.9 = { c''2~ c''2 }

up.10 = { g'2 b'2 }
lo.10 = { e''2 c''2~ }

up.11 = { b'1 }
lo.11 = { c''1 }

up.12 = { a'2 a'2 }
lo.12 = { <b'~ d''~>2 <b' d''>2 }

up.13 = { b'2 b'2 }
lo.13 = { <c''~ e''~>2 <c'' e''>2 }

up.14 = { g'2 g'2 }
lo.14 = { <a'~ c''~ e''~>2 <a' c'' e''>2 }

up.15 = { <g'~ b'~>2 <g' b'>2 }
lo.15 = { c''2 c''2 }

up.16 = { a'2 a'2 }
lo.16 = { <b'~ f''~>2 <b' f''>2 }

upPart = {
  \voiceOne \clef treble \key c \major \time 4/4
  \up.1 | \up.2 | \up.3 | \up.4 | \up.5 | \up.6 | \up.7 | \up.8 | \up.9 | \up.10 | \up.11 | \up.12 | \up.13 | \up.14 | \up.15 | \up.16 | \bar "|."
}
loPart = {
  \voiceTwo \clef treble \key c \major \time 4/4
  \lo.1 | \lo.2 | \lo.3 | \lo.4 | \lo.5 | \lo.6 | \lo.7 | \lo.8 | \lo.9 | \lo.10 | \lo.11 | \lo.12 | \lo.13 | \lo.14 | \lo.15 | \lo.16 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "oboe" } <<
    \new Voice = "upPart" \upPart
    \new Voice = "loPart" \loPart
  >>
  \layout {}
  \midi {}
}
