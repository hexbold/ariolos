\version "2.26.0"
\language "english"

\header { title = "Texts" tagline = ##f }

% Several texts in one system (LilyPond's text staircase), expression text with a dynamic, technique text.

mel.1 = { c''4^"espressivo molto" d''4^"poco a poco" e''4^"dolce" f''4^"rit." }
mel.2 = { g'4\p_\markup { \italic "dolce" } a'4 b'4 c''4 }
mel.3 = { c''4^"pizz." e''4 g''4 c'''4^"arco" }
mel.4 = { e'2_\markup { \italic "cantabile" } g'2^"ten." }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
