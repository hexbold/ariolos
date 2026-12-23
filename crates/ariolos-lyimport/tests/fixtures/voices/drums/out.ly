\version "2.26.0"
\language "english"

\header {
  title = "Short voices of a drum staff"
  tagline = ##f
}

dr.1 = \drummode { << { hh4 <hh sn>4-> hh4 s4 } \\ { bd2 bd2 } >> }

dr.2 = \drummode { << { \tuplet 3/2 { hh8 hh8 hh8 } s2 s4 } \\ { bd1 } >> }

dr.3 = \drummode { << { hh1 } \\ { bd1 } >> }

dr = { \time 4/4 \dr.1 | \dr.2 | \dr.3 | \bar "|." }

\score {
  \new DrumStaff \dr
  \layout {}
  \midi {}
}
