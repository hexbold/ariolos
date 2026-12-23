\version "2.26.0"
\language "english"

\header { title = "Decresc" tagline = ##f }

% The spelled-out hairpins: decresc. with its dashes, beside cresc. and dim.
mel.1 = { c''4\decresc d''4 e''4 f''4\p }
mel.2 = { g''4\cresc f''4 e''4 d''4\f }
mel.3 = { c''4\dim d''4 e''4 f''4\! }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
