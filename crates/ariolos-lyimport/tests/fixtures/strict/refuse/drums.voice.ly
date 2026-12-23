\version "2.26.0"
\language "english"
\header { title = "T" tagline = ##f }
\score {
  \new DrumStaff << \new DrumVoice \drummode { \voiceOne hh8 hh hh hh hh hh hh hh | hh1 | } \new DrumVoice \drummode { \voiceTwo bd4 sn bd sn | bd1 | } >>
  \layout { } \midi { }
}
