\version "2.26.0"
\language "english"
\header { title = "T" tagline = ##f }
global = { \time 4/4 s1 | \time 3/4 s2. | s2. | }
melody = { c'1 | \tuplet 3/2 { \grace b8 c'4 d' e' } c'4 | d'2. | }
\score { \new Staff << \global \melody >> \layout { } \midi { } }
