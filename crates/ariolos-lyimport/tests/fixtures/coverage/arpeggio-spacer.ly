% expect: music.unattached
% what: arpeggio:rest
\version "2.26.0"
\language "english"

\header { title = "arpeggio-spacer" tagline = ##f }

% An arpeggio on a spacer.

mel.1 = { << { s4\arpeggio c''4 d''2 } \\ { a'1 } >> }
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
