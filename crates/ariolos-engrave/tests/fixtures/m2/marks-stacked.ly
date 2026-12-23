\version "2.26.0"
\language "english"

\header { title = "Stacked Marks" tagline = ##f }

% Several marks on one note, ornaments, fermatas on notes, rests and a whole-bar rest.

mel.1 = { c''4-.-> e'4-.-- g'4->-. b'4-^-. }
mel.2 = { a'4\trill d''4\prall f'4\mordent e''4\turn }
mel.3 = { g'4->\trill c''4-.\fermata e'4--\turn b'4->-1 }
mel.4 = { c''2\fermata r4\fermata g'4_\fermata }
mel.5 = { d''2\fermata <c' e' g'>2\fermata }
mel.6 = { R1\fermata }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
