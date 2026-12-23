\version "2.26.0"
\language "english"

\header {
  title = "Nested Slur"
  tagline = ##f
}

% The second slur opens while the first is open: LilyPond draws one slur, from g' to g'.
vn.1 = { d''4( b'4 a'4) }

vn.2 = { g'2.\pp( }

vn.3 = { \grace { a'16 } b'8\p d''16 g''16 fs''8 d''8 b'8 g'8) }

vn.4 = { g'2. }

violin = { \clef treble \key g \major \time 3/4 \vn.1 | \vn.2 | \vn.3 | \vn.4 | \bar "|." }

\score {
  \new Staff \with { instrumentName = "Violin" midiInstrument = "violin" } \violin
  \layout {}
  \midi {}
}
