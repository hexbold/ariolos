\version "2.24.0"
\language "english"
\header { title = "Strings" tagline = ##f }
% LilyPond's string escapes, the empty chord and \resetRelativeOctave
rh.1 = { c'4^"x\ty" d'4_"a\nb" e'4^"c\xd" f'4_"q\"r\\s\'t" }
rh.2 = { <>\p c'4 d'4 e'4 f'4 }
rh.3 = { d'2 \resetRelativeOctave c'' c'2 }
rh.4 = { \tempo "Allegro\tvivace" 4 = 120 g'1 }
free = { <>\p c'4 <> d'4 }
\score {
  \new Staff = "a\tb" { \rh.1 | \rh.2 | \rh.3 | \rh.4 | }
}
