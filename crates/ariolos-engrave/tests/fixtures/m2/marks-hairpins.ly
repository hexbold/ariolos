\version "2.26.0"
\language "english"

\header { title = "Hairpins" tagline = ##f }

% Hairpins ended by \! and by the next dynamic, chains, spelled-out crescendos, a hairpin and a crescendo over line breaks, a hairpin ending on the first note of a line.

mel.1 = { c''4\< d''4 e''4 f''4\! }
mel.2 = { g''2\ff\> e''2\p }
mel.3 = { e'4\p\< f'4 g'4 a'4 }
mel.4 = { b'4\mf\> a'4 g'4 f'4 }
mel.5 = { e'2\pp e'4\< f'4 }
mel.6 = { g'4 a'4 b'4 c''4 }
mel.7 = { d''4 c''4\f\dim b'4 a'4 }
mel.8 = { g'2\p d'4\< e'4 }
mel.9 = { f'4 g'4 a'4 b'4 }
mel.10 = { c''4 d''4 e''4 f''4 }
mel.11 = { g''2\f\> f''2 }
mel.12 = { e''2\! d''2 }
mel.13 = { c''1 }
mel.14 = { b'2 g'2\mf\> }
mel.15 = { a'1\pp }
mel.16 = { c'4\p d'4 e'4 f'4 }
mel.17 = { g'4 a'4 b'4 c''4\cresc }
mel.18 = { d''4 e''4 f''4 g''4 }
mel.19 = { a''2 g''2\ff\> }
mel.20 = { c''1 }
mel.21 = { b'2 a'2 }
mel.22 = { g'1\p }
mel.23 = { e'4\decresc f'4 g'4 a'4 }
mel.24 = { c''1\pp }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \mel.9 | \mel.10 |
  \mel.11 | \mel.12 | \mel.13 | \mel.14 | \mel.15 | \mel.16 | \mel.17 | \mel.18 | \mel.19 | \mel.20 |
  \mel.21 | \mel.22 | \mel.23 | \mel.24 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
