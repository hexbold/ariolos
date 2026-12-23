\version "2.26.0"
\language "english"

\header {
  title = "Slow Waltz"
  composer = "Ariolos example"
  tagline = ##f
}

upper.1 = { b'2-3\p( d''4-5 }
lower.1 = { g,4\sustainOn d4 b4 }

upper.2 = { a'4.-2 b'8-3 a'4-2) }
lower.2 = { fs,4\sustainOff\sustainOn d4 a4 }

upper.3 = { g'2\<( b'4 }
lower.3 = { e,4\sustainOff\sustainOn b,4 g4 }

upper.4 = { e''2.\mf) }
lower.4 = { c4\sustainOff\sustainOn e4 g4 }

upper.5 = { d''4\>( b'4 g'4 }
lower.5 = { b,4\sustainOff\sustainOn g4 d'4 }

upper.6 = { a'2 c''4)\! }
lower.6 = { a,4\sustainOff\sustainOn e4 a4 }

upper.7 = { b'4--\p( a'4-- g'4-- }
lower.7 = { d4\sustainOff\sustainOn g4 b4 }

upper.8 = { fs'2.) }
lower.8 = { d4\sustainOff\sustainOn a4 c'4\sustainOff }

upper.9 = { g'4\mp( b'4 e''4 }
lower.9 = { e4 <g b>2 }

upper.10 = { e''2 c''4) }
lower.10 = { a,4 <a c'>2 }

upper.11 = { fs'4\<( a'4 d''4 }
lower.11 = { d4 <a c'>2 }

upper.12 = { d''2 b'4) }
lower.12 = { g,4 <b d'>2 }

upper.13 = { e'4\mf( g'4 c''4 }
lower.13 = { c4 <g c'>2 }

upper.14 = { c''4. b'8 a'4) }
lower.14 = { a,4 <a c'>2 }

upper.15 = { b'2\>( g'4 }
lower.15 = { d4 <g b>2 }

upper.16 = { a'2.)\! }
lower.16 = { d4 <fs c'>2 }

upper.17 = { b'2\p( d''4 }
lower.17 = { g,4\sustainOn g4 b4 }

upper.18 = { a'4. b'8 a'4) }
lower.18 = { fs,4\sustainOff\sustainOn d4 a4 }

upper.19 = { g'2\<( b'4 }
lower.19 = { e,4\sustainOff\sustainOn b,4 g4 }

upper.20 = { e''2 fs''4 }
lower.20 = { c4\sustainOff\sustainOn e4 c'4 }

upper.21 = { g''2->\f d''4) }
lower.21 = { b,4\sustainOff\sustainOn d4 g4 }

upper.22 = { e''4\>( c''4 a'4 }
lower.22 = { c4\sustainOff\sustainOn e4 a4 }

upper.23 = { g'2^"rit." fs'4\p) }
lower.23 = { d4\sustainOff\sustainOn a4 c'4 }

upper.24 = { <b d' g'>2.\fermata }
lower.24 = { <g, g>2.\sustainOff\sustainOn\fermata }

upper = {
  \clef treble \key g \major \time 3/4 \tempo "Andante" 4 = 96
  \upper.1 | \upper.2 | \upper.3 | \upper.4 | \upper.5 | \upper.6 | \upper.7 | \upper.8 |
  \upper.9 | \upper.10 | \upper.11 | \upper.12 | \upper.13 | \upper.14 | \upper.15 | \upper.16 |
  \upper.17 | \upper.18 | \upper.19 | \upper.20 | \upper.21 | \upper.22 | \upper.23 | \upper.24 | \bar "|."
}
lower = {
  \clef bass \key g \major \time 3/4
  \lower.1 | \lower.2 | \lower.3 | \lower.4 | \lower.5 | \lower.6 | \lower.7 | \lower.8 |
  \lower.9 | \lower.10 | \lower.11 | \lower.12 | \lower.13 | \lower.14 | \lower.15 | \lower.16 |
  \lower.17 | \lower.18 | \lower.19 | \lower.20 | \lower.21 | \lower.22 | \lower.23 | \lower.24 | \bar "|."
}

\score {
  \new PianoStaff \with { instrumentName = "Piano" midiInstrument = "acoustic grand" } <<
    \new Staff \upper
    \new Staff \lower
  >>
  \layout {}
  \midi {}
}
