\version "2.26.0"
\language "english"

\header {
  title = "Chord Ties"
  tagline = ##f
}

% Only some notes of a tied chord continue.
fl.1 = { <b' f''~>2 <c'' f''>4~ <c'' f''>4 }

fl.2 = { <b' e''^~ g''>4. e''8 d''4 <c'' e''~>4 }

fl.3 = { <a' e''>2 \tuplet 3/2 { <a'~ c''>4 <a' d''>4 e''4 } }

fl.4 = { <c' g'>1~ }

fl.5 = { <c'~ e'~ g'>2 \grace { d'8 } <c' e'>2 }

flute = { \clef treble \key c \major \time 4/4 \fl.1 | \fl.2 | \fl.3 | \fl.4 | \fl.5 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "flute" } \flute
  \layout {}
  \midi {}
}
