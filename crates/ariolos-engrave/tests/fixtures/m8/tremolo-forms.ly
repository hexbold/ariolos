\version "2.26.0"
\language "english"

\header { title = "Tremolo" tagline = ##f }

% Tremolos: strokes after a duration, one repeated note, and two notes or chords that add up to one note value.
mel.1 = { c''4:16 c''4:32 c''2:8 }
mel.2 = { <c'' e''>2:16 \repeat tremolo 8 { c''16 } }
mel.3 = { \repeat tremolo 4 { c''16 e''16 } \repeat tremolo 2 { c''16 e''16 } \repeat tremolo 4 { c''32 e''32 } }
mel.4 = { \repeat tremolo 8 { <c'' e''>16 <d'' f''>16 } }
mel.5 = { \repeat tremolo 7 { c''16 e''16 } r8 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
