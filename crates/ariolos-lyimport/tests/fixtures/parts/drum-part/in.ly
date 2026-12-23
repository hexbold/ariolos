\version "2.26.0"
\language "english"

\header {
  title = "Bass Drum"
  tagline = ##f
}

% The bass drum is written on a pitched staff, always on d.
bd.1 = { d4\pp r4 d4 r4 }
bd.2 = { d4-> d8 d8 d2~ }
bd.3 = { d2 r2 }
tp.1 = { a'2 d''2 }
tp.2 = { f''1 }
tp.3 = { d''1 }

bassDrum = { \clef bass \key d \minor \time 4/4 \bd.1 | \bd.2 | \bd.3 | \bar "|." }

trumpet = { \clef treble \key d \minor \time 4/4 \tp.1 | \tp.2 | \tp.3 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Trumpet" midiInstrument = "trumpet" } \trumpet
    \new Staff \with { instrumentName = "Bass Drum" midiInstrument = "bass drum" } \bassDrum
  >>
  \layout {}
  \midi {}
}
