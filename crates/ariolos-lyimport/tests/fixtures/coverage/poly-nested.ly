% expect: poly.count
% what: poly:nested
\version "2.26.0"
\language "english"

\header { title = "poly-nested" tagline = ##f }

% Voices inside a voice of a bar.

up.1 = { << { c''2 << { d''2 } \\ { b'2 } >> } \\ { a'1 } >> }
low.1 = { s1 }
up.2 = { c''1 }
low.2 = { s1 }

upper = {
  \voiceOne \clef treble \key c \major \time 4/4
  \up.1 | \up.2 | \bar "|."
}
lower = {
  \voiceTwo \clef treble \key c \major \time 4/4
  \low.1 | \low.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } << \new Voice = "upper" \upper \new Voice = "lower" \lower >>
  \layout {}
  \midi {}
}
