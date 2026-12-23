\version "2.26.0"
\language "english"

\header { title = "Piano Fingering" tagline = ##f }

% Piano fingering: a finger change and a tie in voice 1 of two voices on the upper staff,
% voice 2's fingering below; chord fingerings in pitch order whatever the source order, above
% the right hand and below the left; forced sides in both hands; changes on the stem side in the
% gap between the staves, on a bar's first and last notes.

sop.1 = { e''4-3 d''8\finger "4-5" ~ d''8 ~ d''4 c''4_1 }
alt.1 = { g'2-1 a'4-2 g'4 }
lh.1 = { <c,-5 g,-1>2 <g,\finger "1-2" c,-5>2 }
sop.2 = { <c''-1 e''-2 g''-5>2 <g''-5 c''-1 e''-3>2 }
alt.2 = { R1 }
lh.2 = { c4^1 e4 <c e g>4\finger "5-4" r4 }
sop.3 = { e''4 d''4 c''2 }
alt.3 = { a'2\finger "5-4" g'2 }
lh.3 = { c4 e4 g4 f,8 g,8^\finger "4-5" }

sop = { \voiceOne \clef treble \key c \major \time 4/4 \sop.1 | \sop.2 | \sop.3 | \bar "|." }
alt = { \voiceTwo \clef treble \key c \major \time 4/4 \alt.1 | \alt.2 | \alt.3 | \bar "|." }
lh = { \clef bass \key c \major \time 4/4 \lh.1 | \lh.2 | \lh.3 | \bar "|." }

\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff <<
      \new Voice \sop
      \new Voice \alt
    >>
    \new Staff \lh
  >>
  \layout {}
  \midi {}
}
