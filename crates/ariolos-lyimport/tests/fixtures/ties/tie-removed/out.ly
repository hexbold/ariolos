\version "2.26.0"
\language "english"

\header {
  title = "Loose Ties"
  tagline = ##f
}

% Ties LilyPond does not draw: into a rest, into another pitch, at the end.
vn.1 = { c''2 r2 }

vn.2 = { d''2 e''2~ }

vn.3 = { <c'' e''>2 <d'' f''>2 }

vn.4 = { R1 }

vn.5 = { g'1 }

violin = { \clef treble \key c \major \time 4/4 \vn.1 | \vn.2 | \vn.3 | \vn.4 | \vn.5 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "violin" } \violin
  \layout {}
  \midi {}
}
