\version "2.26.0"
\language "english"

\header {
  dedication = "Dedication"
  title = "A Lone System On The Last Page"
  subtitle = "Subtitle"
  subsubtitle = "Subsubtitle"
  poet = "Poet"
  composer = "Composer"
  meter = "Meter"
  arranger = "Arranger"
  piece = "Piece"
  opus = "Op. 1"
  tagline = ##f
}

% Six systems of five staves under a tall title block: page 1 holds two of them, a later
% page three. Three pages are needed. The last page keeps one system (2 + 3 + 1, as LilyPond
% sets them) rather than pages 2 and 3 holding two each with page 2 spread (2 + 2 + 2).

lead.1 = { c''4.\f g'8 a'2 }
pnoR.1 = { g8\mf c'8 e'8 c'8 g8 c'8 e'8 c'8 }
pnoL.1 = { <c g>1 }
pad.1 = { <g c' e'>1\mp }
bassLine.1 = { c,2\mf c,4. c,8 }

lead.2 = { c''4. g'8 a'2 }
pnoR.2 = { g8 c'8 e'8 c'8 g8 c'8 e'8 c'8 }
pnoL.2 = { <c g>1 }
pad.2 = { <g c' e'>1 }
bassLine.2 = { c,2 c,4. c,8 }

lead.3 = { c''4. g'8 a'2 }
pnoR.3 = { g8 c'8 e'8 c'8 g8 c'8 e'8 c'8 }
pnoL.3 = { <c g>1 }
pad.3 = { <g c' e'>1 }
bassLine.3 = { c,2 c,4. c,8 }

lead.4 = { c''4. g'8 a'2 }
pnoR.4 = { g8 c'8 e'8 c'8 g8 c'8 e'8 c'8 }
pnoL.4 = { <c g>1 }
pad.4 = { <g c' e'>1 }
bassLine.4 = { c,2 c,4. c,8 }

lead.5 = { c''4. g'8 a'2 }
pnoR.5 = { g8 c'8 e'8 c'8 g8 c'8 e'8 c'8 }
pnoL.5 = { <c g>1 }
pad.5 = { <g c' e'>1 }
bassLine.5 = { c,2 c,4. c,8 }

lead.6 = { c''4. g'8 a'2 }
pnoR.6 = { g8 c'8 e'8 c'8 g8 c'8 e'8 c'8 }
pnoL.6 = { <c g>1 }
pad.6 = { <g c' e'>1 }
bassLine.6 = { c,2 c,4. c,8 }

lead.7 = { c''4. g'8 a'2 }
pnoR.7 = { g8 c'8 e'8 c'8 g8 c'8 e'8 c'8 }
pnoL.7 = { <c g>1 }
pad.7 = { <g c' e'>1 }
bassLine.7 = { c,2 c,4. c,8 }

lead.8 = { c''4. g'8 a'2 }
pnoR.8 = { g8 c'8 e'8 c'8 g8 c'8 e'8 c'8 }
pnoL.8 = { <c g>1 }
pad.8 = { <g c' e'>1 }
bassLine.8 = { c,2 c,4. c,8 }

lead.9 = { c''4. g'8 a'2 }
pnoR.9 = { g8 c'8 e'8 c'8 g8 c'8 e'8 c'8 }
pnoL.9 = { <c g>1 }
pad.9 = { <g c' e'>1 }
bassLine.9 = { c,2 c,4. c,8 }

lead.10 = { c''4. g'8 a'2 }
pnoR.10 = { g8 c'8 e'8 c'8 g8 c'8 e'8 c'8 }
pnoL.10 = { <c g>1 }
pad.10 = { <g c' e'>1 }
bassLine.10 = { c,2 c,4. c,8 }

lead.11 = { c''4. g'8 a'2 }
pnoR.11 = { g8 c'8 e'8 c'8 g8 c'8 e'8 c'8 }
pnoL.11 = { <c g>1 }
pad.11 = { <g c' e'>1 }
bassLine.11 = { c,2 c,4. c,8 }

lead.12 = { c''4. g'8 a'2 }
pnoR.12 = { g8 c'8 e'8 c'8 g8 c'8 e'8 c'8 }
pnoL.12 = { <c g>1 }
pad.12 = { <g c' e'>1 }
bassLine.12 = { c,2 c,4. c,8 }

lead.13 = { c''4. g'8 a'2 }
pnoR.13 = { g8 c'8 e'8 c'8 g8 c'8 e'8 c'8 }
pnoL.13 = { <c g>1 }
pad.13 = { <g c' e'>1 }
bassLine.13 = { c,2 c,4. c,8 }

lead.14 = { c''4. g'8 a'2 }
pnoR.14 = { g8 c'8 e'8 c'8 g8 c'8 e'8 c'8 }
pnoL.14 = { <c g>1 }
pad.14 = { <g c' e'>1 }
bassLine.14 = { c,2 c,4. c,8 }

lead.15 = { c''4. g'8 a'2 }
pnoR.15 = { g8 c'8 e'8 c'8 g8 c'8 e'8 c'8 }
pnoL.15 = { <c g>1 }
pad.15 = { <g c' e'>1 }
bassLine.15 = { c,2 c,4. c,8 }

lead.16 = { c''4. g'8 a'2 }
pnoR.16 = { g8 c'8 e'8 c'8 g8 c'8 e'8 c'8 }
pnoL.16 = { <c g>1 }
pad.16 = { <g c' e'>1 }
bassLine.16 = { c,2 c,4. c,8 }

lead.17 = { c''4. g'8 a'2 }
pnoR.17 = { g8 c'8 e'8 c'8 g8 c'8 e'8 c'8 }
pnoL.17 = { <c g>1 }
pad.17 = { <g c' e'>1 }
bassLine.17 = { c,2 c,4. c,8 }

lead.18 = { c''4. g'8 a'2 }
pnoR.18 = { g8 c'8 e'8 c'8 g8 c'8 e'8 c'8 }
pnoL.18 = { <c g>1 }
pad.18 = { <g c' e'>1 }
bassLine.18 = { c,2 c,4. c,8 }

lead.19 = { c''4. g'8 a'2 }
pnoR.19 = { g8 c'8 e'8 c'8 g8 c'8 e'8 c'8 }
pnoL.19 = { <c g>1 }
pad.19 = { <g c' e'>1 }
bassLine.19 = { c,2 c,4. c,8 }

lead.20 = { c''4. g'8 a'2 }
pnoR.20 = { g8 c'8 e'8 c'8 g8 c'8 e'8 c'8 }
pnoL.20 = { <c g>1 }
pad.20 = { <g c' e'>1 }
bassLine.20 = { c,2 c,4. c,8 }

lead.21 = { c''4. g'8 a'2 }
pnoR.21 = { g8 c'8 e'8 c'8 g8 c'8 e'8 c'8 }
pnoL.21 = { <c g>1 }
pad.21 = { <g c' e'>1 }
bassLine.21 = { c,2 c,4. c,8 }

lead.22 = { c''4. g'8 a'2 }
pnoR.22 = { g8 c'8 e'8 c'8 g8 c'8 e'8 c'8 }
pnoL.22 = { <c g>1 }
pad.22 = { <g c' e'>1 }
bassLine.22 = { c,2 c,4. c,8 }

lead.23 = { c''4. g'8 a'2 }
pnoR.23 = { g8 c'8 e'8 c'8 g8 c'8 e'8 c'8 }
pnoL.23 = { <c g>1 }
pad.23 = { <g c' e'>1 }
bassLine.23 = { c,2 c,4. c,8 }

melWords = \lyricmode { Am -- ber skies Am -- ber skies Am -- ber skies Am -- ber skies Am -- ber skies Am -- ber skies Am -- ber skies Am -- ber skies Am -- ber skies Am -- ber skies Am -- ber skies Am -- ber skies Am -- ber skies Am -- ber skies Am -- ber skies Am -- ber skies Am -- ber skies Am -- ber skies Am -- ber skies Am -- ber skies Am -- ber skies Am -- ber skies Am -- ber skies }
leadPart = { \clef treble \key c \major \time 4/4 \tempo "Slow ballad" 4 = 72 \lead.1 | \lead.2 | \lead.3 | \lead.4 | \lead.5 | \lead.6 | \lead.7 | \lead.8 | \lead.9 | \lead.10 | \lead.11 | \lead.12 | \lead.13 | \lead.14 | \lead.15 | \lead.16 | \lead.17 | \lead.18 | \lead.19 | \lead.20 | \lead.21 | \lead.22 | \lead.23 | \bar "|." }
rhPart = { \clef treble \key c \major \time 4/4 \pnoR.1 | \pnoR.2 | \pnoR.3 | \pnoR.4 | \pnoR.5 | \pnoR.6 | \pnoR.7 | \pnoR.8 | \pnoR.9 | \pnoR.10 | \pnoR.11 | \pnoR.12 | \pnoR.13 | \pnoR.14 | \pnoR.15 | \pnoR.16 | \pnoR.17 | \pnoR.18 | \pnoR.19 | \pnoR.20 | \pnoR.21 | \pnoR.22 | \pnoR.23 | \bar "|." }
lhPart = { \clef bass \key c \major \time 4/4 \pnoL.1 | \pnoL.2 | \pnoL.3 | \pnoL.4 | \pnoL.5 | \pnoL.6 | \pnoL.7 | \pnoL.8 | \pnoL.9 | \pnoL.10 | \pnoL.11 | \pnoL.12 | \pnoL.13 | \pnoL.14 | \pnoL.15 | \pnoL.16 | \pnoL.17 | \pnoL.18 | \pnoL.19 | \pnoL.20 | \pnoL.21 | \pnoL.22 | \pnoL.23 | \bar "|." }
padPart = { \clef treble \key c \major \time 4/4 \pad.1 | \pad.2 | \pad.3 | \pad.4 | \pad.5 | \pad.6 | \pad.7 | \pad.8 | \pad.9 | \pad.10 | \pad.11 | \pad.12 | \pad.13 | \pad.14 | \pad.15 | \pad.16 | \pad.17 | \pad.18 | \pad.19 | \pad.20 | \pad.21 | \pad.22 | \pad.23 | \bar "|." }
bassPart = { \clef bass \key c \major \time 4/4 \bassLine.1 | \bassLine.2 | \bassLine.3 | \bassLine.4 | \bassLine.5 | \bassLine.6 | \bassLine.7 | \bassLine.8 | \bassLine.9 | \bassLine.10 | \bassLine.11 | \bassLine.12 | \bassLine.13 | \bassLine.14 | \bassLine.15 | \bassLine.16 | \bassLine.17 | \bassLine.18 | \bassLine.19 | \bassLine.20 | \bassLine.21 | \bassLine.22 | \bassLine.23 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Voice" midiInstrument = "choir aahs" } \new Voice = "mel" { \leadPart }
    \new Lyrics \lyricsto "mel" \melWords
    \new PianoStaff \with { instrumentName = "Piano" midiInstrument = "acoustic grand" } <<
      \new Staff \rhPart
      \new Staff \lhPart
    >>
    \new Staff \with { instrumentName = "Strings" midiInstrument = "string ensemble 1" } \padPart
    \new Staff \with { instrumentName = "Bass" midiInstrument = "acoustic bass" } \bassPart
  >>
  \layout {}
  \midi {}
}
