\version "2.24.0"
\header { title = "Drums" tagline = ##f }
drumsPart = \drummode {
  bd4 sn bd sn | % backbeat groove
  bd8 bd sn4 bd sn | % pushed kick
  hh4 hh hh hh | % hats alone
  bd1 | % final hit
}
\score {
  \new DrumStaff \drumsPart
  \layout { }
  \midi { }
}
