% expect: L3.text_only
% what: \cadenzaOn
\version "2.26.0"
\language "english"

\header { title = "cadenza-in-bar" tagline = ##f }

% Unmetered music inside a bar: the bar cannot be read note by note.

mel.1 = { \cadenzaOn c''4 d''4 e''4 f''4 \cadenzaOff }
mel.2 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
