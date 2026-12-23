\version "2.26.0"
\language "english"

\header { title = "Counted repeats" tagline = ##f }

% Repeats played three and four times without endings print their count over the closing
% sign; the second ends where the next repeat starts (:|.|:), a repeat played twice prints none.
mel.1 = { c''4 d''4 e''4 f''4 }
mel.2 = { g''2 g''2 }
mel.3 = { a''4 g''4 f''4 e''4 }
mel.4 = { d''1 }
mel.5 = { e''2 c''2 }
mel.6 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \repeat volta 3 { \mel.1 | \mel.2 | } \repeat volta 4 { \mel.3 | }
  \repeat volta 2 { \mel.4 | \mel.5 | } \mel.6 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
