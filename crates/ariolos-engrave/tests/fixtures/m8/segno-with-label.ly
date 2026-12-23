\version "2.26.0"
\language "english"

\header { title = "segno with label" tagline = ##f }

% A segno and a rehearsal mark at one bar line: the sign under the mark.

mel.1 = { c''4 d''4 e''4 f''4 }
mel.2 = { g''2 e''2 }
mel.3 = { d''4 c''4 b'4 a'4 }
mel.4 = { g'1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \segnoMark \default \mark \default \mel.3 | \mel.4 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
