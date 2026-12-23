\version "2.26.0"
\language "english"

\header { title = "Accidental Columns" tagline = ##f }

% Accidental stacks: octaves in one column, signs on seconds with both stem directions, six signs, signs on ledger lines, signs in two voices.

mel.1 = { <bf bf' f''>2 <cs' fs' cs''>2 }
mel.2 = { <cs' ds' es' fs'>2 <ef'' f'' gf''>2 }
mel.3 = { <c' ef' gf' bf' df'' ff''>1 }
mel.4 = { <cs' e' gs' bs' ds'' fss''>1 }
mel.5 = { << { fs''4 ef''4 cs''2 } \\ { as'4 c''4 cs''2 } >> }
mel.6 = { <a cs' e'>2 <fs'' as'' cs'''>2 }
mel.7 = { <bf ef' af' df''>2 <fs' gs' as'>2 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
