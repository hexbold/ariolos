\version "2.26.0"
\language "english"
\header { title = "Alt comment" tagline = ##f }
music = {
  \repeat volta 2 { c'1 | }
  \alternative {
    { d'1 | }
    % between the endings
    { e'1 | }
  }
}
\score {
  \new Staff \music
  \layout { }
  \midi { }
}
