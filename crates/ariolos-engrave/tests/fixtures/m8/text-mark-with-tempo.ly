\version "2.26.0"
\language "english"

\header { title = "text mark with tempo" tagline = ##f }

% A text mark and a tempo at one bar line: the text nearer the staff.

mel.1 = { c''4 d''4 e''4 f''4 }
mel.2 = { g''2 e''2 }
mel.3 = { d''4 c''4 b'4 a'4 }
mel.4 = { g'1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \textMark "Solo" \tempo "Meno mosso" \mel.3 | \mel.4 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
