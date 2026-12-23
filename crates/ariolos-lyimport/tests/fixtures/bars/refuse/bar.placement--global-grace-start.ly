\version "2.26.0"
\language "english"
\header { title = "Global grace start" tagline = ##f }
global = { \key g \major \time 3/4 \tempo 4 = 100 s2.*2 \bar "|." }
melody = { \grace fs'8 g'2. | a'2. | }
\score {
  \new Staff << \global \melody >>
  \layout { }
  \midi { }
}
