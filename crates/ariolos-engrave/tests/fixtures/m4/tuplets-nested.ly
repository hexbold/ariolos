\version "2.26.0"
\language "english"

\header { title = "A Tuplet Inside A Tuplet" tagline = ##f }

% Bar 1: a triplet of eighths in the middle of a triplet of quarters. Bar 2: at its start.

vn.1 = { \tuplet 3/2 { c''4 \tuplet 3/2 { d''8 e''8 f''8 } g''4 } c''2 }
vn.2 = { \tuplet 3/2 { \tuplet 3/2 { g'8 a'8 b'8 } c''4 d''4 } e''2 }

violin = {
  \clef treble \key c \major \time 4/4
  \vn.1 | \vn.2 | \bar "|."
}

\score {
  \new Staff \with { instrumentName = "Violin" midiInstrument = "violin" } \violin
  \layout {}
  \midi {}
}
