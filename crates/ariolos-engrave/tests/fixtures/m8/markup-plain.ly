\version "2.26.0"
\language "english"

\header { title = "Text" tagline = ##f }

% Texts: a string and a markup without a side (above), plain markup with and without braces, italic markup without braces, an italic group of words, plain words.
mel.1 = { c''4-"pizz." c''4-\markup { "arco" } c''4^\markup "plain" c''4_\markup \italic "dolce" }
mel.2 = { c''2^\markup \italic { molto espressivo } c''2_\markup { poco a poco } }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
