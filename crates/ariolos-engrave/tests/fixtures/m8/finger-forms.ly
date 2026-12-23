\version "2.26.0"
\language "english"

\header { title = "Finger forms" tagline = ##f }

% Finger changes as LilyPond also writes them: with a dash, one finger, three fingers, equal fingers, spaces, on a rest.
mel.1 = { c''4-\finger "4-5" c''4\finger 3 c''4\finger "3" c''4\finger "1-2-3" }
mel.2 = { c''4\finger "4-4" c''4\finger "2 - 3" c''4\finger "0-6" r4\finger "1-2" }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
