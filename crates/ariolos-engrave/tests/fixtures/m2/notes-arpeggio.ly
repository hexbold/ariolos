\version "2.26.0"
\language "english"

\header { title = "Arpeggiated Chords" tagline = ##f }

% Arpeggios on chords of different spans, with accidentals and seconds, in one staff and in both staves of a piano.

upper.1 = { <c' e' g' c''>4\arpeggio <d' fs' a'>4\arpeggio <e' g' b' e''>2\arpeggio }
lower.1 = { <c, g, c>2\arpeggio <e, b, e g>2\arpeggio }

upper.2 = { <f' a' c'' f''>2\arpeggio <g' bf' cs'' e''>4\arpeggio <a' b' d''>4\arpeggio }
lower.2 = { <f, c f a>4\arpeggio r4 <g, d g bf>2\arpeggio }

upper.3 = { c''8 <e' g' c''>8\arpeggio d''8 e''8 <c' f' a' f''>2\arpeggio }
lower.3 = { <c e g c'>2\arpeggio <f, c a>2\arpeggio }

upper.4 = { <c' e' g' c'' e''>1\arpeggio }
lower.4 = { <c, c g>1\arpeggio }

upper = {
  \clef treble \key c \major \time 4/4
  \upper.1 | \upper.2 | \upper.3 | \upper.4 | \bar "|."
}
lower = {
  \clef bass \key c \major \time 4/4
  \lower.1 | \lower.2 | \lower.3 | \lower.4 | \bar "|."
}

\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff \upper
    \new Staff \lower
  >>
  \layout {}
  \midi {}
}
