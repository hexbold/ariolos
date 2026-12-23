\version "2.26.0"
\language "english"

\header { title = "Chord Seconds" tagline = ##f }

% Seconds put one head on the other side of the stem; clusters, same-letter pairs, whole and dotted chords.

mel.1 = { <c' d'>4 <d' e'>4 <e' f'>4 <f' g'>4 }
mel.2 = { <c'' d''>4 <d'' e''>4 <e'' f''>4 <f'' g''>4 }
mel.3 = { <b' c''>4 <b d'>4 <a' b'>4 <b' c''>4 }
mel.4 = { <c' d' e'>4 <d' e' f'>4 <e' f' g'>4 <c'' d'' e''>4 }
mel.5 = { <c' d' e' f'>4 <c'' d'' e'' f''>4 <c' e' g' b'>2 }
mel.6 = { <c' cs'>4 <e' ef'>4 <f'' fs''>4 <b' bf'>4 }
mel.7 = { <c' d'>1 }
mel.8 = { <e'' f''>2 <g' a'>2 }
mel.9 = { <c' d'>2. <e'' f''>4 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \mel.9 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
