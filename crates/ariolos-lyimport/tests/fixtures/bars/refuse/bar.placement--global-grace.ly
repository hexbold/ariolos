\version "2.26.0"
\language "english"
\header { title = "Global grace" tagline = ##f }
global = { \time 4/4 s1 \time 3/4 s2. \key g \major s2. \bar "||" s2. }
melody = { c'1 | \grace b8 c'2. | \grace e'16 fs'2. | \grace a'8 g'2. | }
\score {
  \new Staff << \global \melody >>
  \layout { }
  \midi { }
}
