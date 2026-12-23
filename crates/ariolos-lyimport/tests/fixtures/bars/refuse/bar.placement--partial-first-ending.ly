\version "2.26.0"
\language "english"
\header { title = "T" tagline = ##f }
global = { \time 4/4 s1*2 \time 2/4 s2*3 \time 4/4 s1 \bar "|." }
melody = { c'1 | \repeat volta 2 { d'1 | } \alternative { { e'2 | } { f'2 | } } g'2 | a'1 | }
\score { \new Staff << \global \melody >> \layout { } \midi { } }
