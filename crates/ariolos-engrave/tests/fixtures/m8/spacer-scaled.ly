\version "2.26.0"
\language "english"

\header { title = "Spacer" tagline = ##f }

% Spacers with a factor: in the lower voice of a bar and as a silent bar.
mel.1 = { << { c''2 d''2 } \\ { s4*2 g'2 } >> }
mel.2 = { << { e''1 } \\ { s8*8 } >> }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
