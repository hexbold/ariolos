\version "2.26.0"
\language "english"

\header {
  title = "Unknown Instrument"
  tagline = ##f
}

% A snare drum on two pitches is no one drum: it stays a pitched staff, played as LilyPond
% plays a name it does not know.
sn.1  = { c'4  c'4  e'4 c'4 }
mel.1 = { e''4 g''4 c'''2   }

snare = { \clef treble \key c \major \time 4/4 \sn.1 | \bar "|." }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Snare" midiInstrument = "acoustic grand" } \snare
    \new Staff \with { instrumentName = "Theremin" midiInstrument = "acoustic grand" } \melody
  >>
  \layout {}
  \midi {}
}
