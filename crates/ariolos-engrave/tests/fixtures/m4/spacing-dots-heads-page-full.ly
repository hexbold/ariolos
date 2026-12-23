\version "2.26.0"
\language "english"

\header { title = "Dots Before Heads On A Full Page" tagline = ##f }

% Thirty-six bars of dotted notes, each dot before the head of the next note, no sign. With
% the white a dot keeps before the next ink and a squeezed gap after a dot giving up white
% only, the cheapest lines at staff sizes of 2.66 to 2.7 mm are twelve of three bars on two
% pages. Without those rules nine lines of four bars fit one page, three lines fewer, at
% little more cost: the lines squeezed hard give the rules up, the others keep them.

hn.1 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.2 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.3 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.4 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.5 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.6 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.7 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.8 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.9 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.10 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.11 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.12 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.13 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.14 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.15 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.16 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.17 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.18 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.19 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.20 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.21 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.22 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.23 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.24 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.25 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.26 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.27 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.28 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.29 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.30 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.31 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.32 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.33 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.34 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.35 = { e'8. f'16 g'8. a'16 b'4. c''8 }
hn.36 = { e'8. f'16 g'8. a'16 b'4. c''8 }

hnPart = { \clef treble \key c \major \time 4/4 \hn.1 | \hn.2 | \hn.3 | \hn.4 | \hn.5 | \hn.6 | \hn.7 | \hn.8 | \hn.9 | \hn.10 | \hn.11 | \hn.12 | \hn.13 | \hn.14 | \hn.15 | \hn.16 | \hn.17 | \hn.18 | \hn.19 | \hn.20 | \hn.21 | \hn.22 | \hn.23 | \hn.24 | \hn.25 | \hn.26 | \hn.27 | \hn.28 | \hn.29 | \hn.30 | \hn.31 | \hn.32 | \hn.33 | \hn.34 | \hn.35 | \hn.36 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Horn" midiInstrument = "french horn" } { \hnPart }
  >>
  \layout {}
  \midi {}
}
