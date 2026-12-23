\version "2.26.0"
\language "english"

\header { title = "Breve" tagline = ##f }

% Breves: a note and a rest, a breve tied to a whole note, a dotted breve chord, a whole-bar rest of a breve.
mel.1 = { c''\breve }
mel.2 = { r\breve c''1 }
mel.3 = { c''\breve~ c''1 }
mel.4 = { <c'' e''>\breve. }
mel.5 = { R\breve }

mel = {
  \clef treble \key c \major \time 4/2
  \mel.1 | \time 6/2 \mel.2 | \mel.3 | \mel.4 | \time 2/1 \mel.5 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
