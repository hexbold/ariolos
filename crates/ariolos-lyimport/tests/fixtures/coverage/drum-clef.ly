% expect: meaning.notation
\version "2.26.0"
\language "english"

\header { title = "drum-clef" tagline = ##f }

% A treble clef on a drum staff.

dr.1 = \drummode { bd4 sn4 bd4 sn4 }
dr.2 = \drummode { bd1 }

drumsPart = {
  \clef treble \time 4/4
  \dr.1 | \dr.2 | \bar "|."
}

\score {
  \new DrumStaff \with { instrumentName = "Drums" } \drumsPart
  \layout {}
  \midi {}
}
