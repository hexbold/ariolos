\version "2.26.0"
\language "english"

\header { title = "Dots On A Full Page" tagline = ##f }

% Thirty-six bars of dotted notes, each dot before the sharp of the next note. With the white a
% dot keeps before the next ink and a squeezed gap after a dot giving up white only, lines of
% four bars are too tight: at staff sizes of 2.3 to 2.4 mm the cheapest lines (twelve of three
% bars) take two pages. At 2.3 mm ten lines fit one page when the lines squeezed hard give up
% the white-only squeeze; at 2.35 and 2.4 mm only the white before the sharps would save that
% page, and it stays: a dot nearer a sign reads with it (G.#A).

hn.1 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.2 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.3 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.4 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.5 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.6 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.7 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.8 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.9 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.10 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.11 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.12 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.13 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.14 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.15 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.16 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.17 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.18 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.19 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.20 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.21 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.22 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.23 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.24 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.25 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.26 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.27 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.28 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.29 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.30 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.31 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.32 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.33 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.34 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.35 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }
hn.36 = { e'8. fs'16 g'8. as'16 b'4. cs''8 }

hnPart = { \clef treble \key c \major \time 4/4 \hn.1 | \hn.2 | \hn.3 | \hn.4 | \hn.5 | \hn.6 | \hn.7 | \hn.8 | \hn.9 | \hn.10 | \hn.11 | \hn.12 | \hn.13 | \hn.14 | \hn.15 | \hn.16 | \hn.17 | \hn.18 | \hn.19 | \hn.20 | \hn.21 | \hn.22 | \hn.23 | \hn.24 | \hn.25 | \hn.26 | \hn.27 | \hn.28 | \hn.29 | \hn.30 | \hn.31 | \hn.32 | \hn.33 | \hn.34 | \hn.35 | \hn.36 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Horn" midiInstrument = "french horn" } { \hnPart }
  >>
  \layout {}
  \midi {}
}
