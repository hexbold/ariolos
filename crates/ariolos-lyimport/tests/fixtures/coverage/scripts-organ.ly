% expect: music.unsupported
% what: \lheel
\version "2.26.0"
\language "english"

\header { title = "scripts-organ" tagline = ##f }

% Organ pedal marks and the signum congruentiae.
mel.1 = { c''4\lheel c''4\rheel c''4\ltoe c''4\signumcongruentiae }
mel.2 = { d''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
