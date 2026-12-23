\version "2.24.0"
\language "english"

\header { title = "Beat" }

global = { \time 4/4 }
drumsPart = \drummode { bd4 sn4 bd4 sn4 | bd4 sn4 bd8 bd8 sn4 | }
\score {
  \new DrumStaff << \global \drumsPart >>
  \layout { }
  \midi { }
}
