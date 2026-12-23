\version "2.24.0"
\header { title = "Q" tagline = ##f }
melody = {
  <c' e' g'>4 q q q | % tonic chord
  q2 q | % still tonic
  <d' f' a'>4 q q q | % supertonic
  q1 | % held
}
\score {
  \new Staff \melody
  \layout { }
  \midi { }
}
