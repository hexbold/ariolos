\version "2.26.0"
\language "english"

\header { title = "Chord Member Ties" tagline = ##f }

% Ties on single chord members; repeated chords written out.

mel.1 = { <f a~>2 <f a>2 }
mel.2 = { <c e~ g>2 <c e g>2 }
mel.3 = { <af, ef~>2 <g, ef~>2 }
mel.4 = { <g, ef>1 }
mel.5 = { <c e~>2 e2~ }
mel.6 = { e1 }
mel.7 = { <df af~>2 <cf af~>2 }
mel.8 = { <cf af>1 }
mel.9 = { <c e g~>2 <d f g>2 }
mel.10 = { <c~ e g~>2 <c e g>2 }
mel.11 = { <af, ef~>2 <af, ef>2 }

mel = {
  \clef bass \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \mel.9 | \mel.10 |
  \mel.11 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
