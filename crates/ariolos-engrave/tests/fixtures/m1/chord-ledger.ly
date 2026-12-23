\version "2.26.0"
\language "english"

\header { title = "Wide Chords and Ledger Lines" tagline = ##f }

% Chords reaching three ledger lines above and below; one ledger line is shared by all heads on it; dotted chords.

mel.1 = { <a c' e'>2 <d f a>2 }
mel.2 = { <c''' e''' g'''>2 <a'' c''' e'''>2 }
mel.3 = { <e c' g' c'' g''>1 }
mel.4 = { <f a c' e' g' b' d'' f'' a'' c''' e'''>1 }
mel.5 = { <c' e' g'>2. <b d'' f''>4 }
mel.6 = { <a, c e>4 <d, f, a,>4 <e'' g'' b''>4 <a'' c''' e'''>4 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
