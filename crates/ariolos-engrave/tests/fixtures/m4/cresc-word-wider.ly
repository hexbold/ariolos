\version "2.26.0"
\language "english"

\header { title = "A Crescendo Word Wider Than Its Span" tagline = ##f }

% A spelled-out crescendo or diminuendo longer than its span gets room for its word, so the
% dynamic it leads to, or the next word, stands beside it in one row (tests/rows.rs).

% Bar 1: the word starts on a sixteenth and ends on the next one's dynamic.
% Bar 2: it ends on the next note with no dynamic, and a new word starts there.
% Bar 3: after an expression text, ending on the next note's dynamic.

fl.1 = { c''16\cresc d''16\f   e''8      f''4      g''16\dim  f''16\p  e''8     d''4   }
fl.2 = { c''16\cresc d''16\!\dim e''16\! f''16\cresc g''8\!   a''8     g''2            }
fl.3 = { c''8_\markup { \italic "dolce" }\decresc  d''8\pp  e''4  f''16\p\cresc g''16\ff  a''8  g''4 }
fl.4 = { c''1                                                                          }

flPart = {
  \clef treble \key c \major \time 4/4
  \fl.1 | \fl.2 | \fl.3 | \fl.4 | \bar "|."
}

\score {
  \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \flPart
  \layout {}
  \midi {}
}
