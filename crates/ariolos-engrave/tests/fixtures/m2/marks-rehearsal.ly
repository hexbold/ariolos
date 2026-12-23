\version "2.26.0"
\language "english"

\header { title = "Rehearsal Marks" tagline = ##f }

% Rehearsal marks, section labels, a mark together with a tempo change.

mel.1 = { c''4 d''4 e''4 f''4 }
mel.2 = { g''1 }
mel.3 = { e''4 d''4 c''4 d''4 }
mel.4 = { e''1 }
mel.5 = { a''4 g''4 f''4 e''4 }
mel.6 = { d''1 }
mel.7 = { c'''4 b''4 a''4 g''4 }
mel.8 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4 \tempo "Moderato" 4 = 100 \sectionLabel "Intro"
  \mel.1 | \mel.2 |
  \mark \default
  \mel.3 | \mel.4 |
  \tempo "Più mosso" 4 = 120 \mark \default
  \mel.5 | \mel.6 |
  \sectionLabel "Chorus"
  \mel.7 | \mel.8 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
