\version "2.26.0"
\language "english"

\header { title = "Accidental Stacks in Chords" tagline = ##f }

% Accidentals of one chord are stacked in columns; double signs, naturals after sharps, forced and cautionary.

mel.1 = { <c' ef' g' bf'>4 <cs' e' gs' b'>4 <df' f' af' c''>4 <d' fs' a' cs''>4 }
mel.2 = { <cs' es' gs' b' ds''>2 <cf' ef' gf' bf' df''>2 }
mel.3 = { <c' e' g' b' d'' f''>4 <cs' e' g' bf' d'' fs''>4 <c'' e'' g'' bf'' df''' f'''>2 }
mel.4 = { <e' fs' gs'>4 <bf' b' cs''>4 <f' fs'>4 <g' gs' a'>4 }
mel.5 = { <css' ess' gss'>2 <bff' dff'' fff''>2 }
mel.6 = { <fs' a' cs''>4 <f' a' c''>4 <fs'' a'' cs'''>4 <f'' a'' c'''>4 }
mel.7 = { <c'! e'? g'>1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
