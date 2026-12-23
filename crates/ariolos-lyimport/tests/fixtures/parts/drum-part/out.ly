\version "2.26.0"
\language "english"

\header {
  title = "Bass Drum"
  tagline = ##f
}

% The bass drum is written on a pitched staff, always on d.
bd.1 = \drummode { bassdrum4\pp r4 bassdrum4 r4 }
tp.1 =           { a'2             d''2         }

bd.2 = \drummode { bassdrum4-> bassdrum8 bassdrum8 bassdrum2~ }
tp.2 =           { f''1                                       }

bd.3 = \drummode { bassdrum2 r2 }
tp.3 =           { d''1         }

bassDrum = { \time 4/4 \bd.1 | \bd.2 | \bd.3 | \bar "|." }

trumpet = { \clef treble \key d \minor \time 4/4 \tp.1 | \tp.2 | \tp.3 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Trumpet" midiInstrument = "trumpet" } \trumpet
    \new DrumStaff \with { instrumentName = "Bass Drum" } \bassDrum
  >>
  \layout {}
  \midi {}
}
