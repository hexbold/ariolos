\version "2.26.0"
\language "english"

\header { title = "Waltz in F" tagline = ##f }

% A 3/4 piano piece with a pickup: melody over oom-pah-pah, ties, accidentals of secondary dominants.

upper.0 = { c''4 }
lower.0 = { r4 }

upper.1 = { f''2         e''8    d''8 }
lower.1 = { f,4  <a c'>4 <a c'>4 }

upper.2 = { c''2.~ }
lower.2 = { c4     <e g bf>4 <e g bf>4 }

upper.3 = { c''4 d''4    e''4 }
lower.3 = { f,4  <a c'>4 <a c'>4 }

upper.4 = { f''2           c''4 }
lower.4 = { bf,4 <d f bf>4 <d f bf>4 }

upper.5 = { a'2           c''4 }
lower.5 = { c4  <f a c'>4 <f a c'>4 }

upper.6 = { bf'2           g'4 }
lower.6 = { c,4  <e g bf>4 <e g bf>4 }

upper.7 = { <a' c''>2. }
lower.7 = { f,4        <a c'>4 <a c'>4 }

upper.8 = { <a' c''>2 r4 }
lower.8 = { f,2       r4 }

upper.9 = { d''2           f''4 }
lower.9 = { d4   <f a d'>4 <f a d'>4 }

upper.10 = { e''2              cs''4 }
lower.10 = { a,4  <cs' e' g'>4 <cs' e' g'>4 }

upper.11 = { d''2           a'4 }
lower.11 = { d4   <f a d'>4 <f a d'>4 }

upper.12 = { g'4 bf'4        d''4 }
lower.12 = { g,4 <bf d' g'>4 <bf d' g'>4 }

upper.13 = { e''4 g''4      bf''4 }
lower.13 = { c4   <e g bf>4 <e g bf>4 }

upper.14 = { a''2           f''4 }
lower.14 = { c4   <f a c'>4 <f a c'>4 }

upper.15 = { g''2           e''4 }
lower.15 = { c4   <e g bf>4 <e g bf>4 }

upper.16 = { f''2. }
lower.16 = { f,2. }

upper = {
  \clef treble \key f \major \time 3/4 \partial 4
  \upper.0 | \upper.1 | \upper.2 | \upper.3 | \upper.4 | \upper.5 | \upper.6 | \upper.7 |
  \upper.8 | \upper.9 | \upper.10 | \upper.11 | \upper.12 | \upper.13 | \upper.14 | \upper.15 |
  \upper.16 | \bar "|."
}
lower = {
  \clef bass \key f \major \time 3/4 \partial 4
  \lower.0 | \lower.1 | \lower.2 | \lower.3 | \lower.4 | \lower.5 | \lower.6 | \lower.7 |
  \lower.8 | \lower.9 | \lower.10 | \lower.11 | \lower.12 | \lower.13 | \lower.14 | \lower.15 |
  \lower.16 | \bar "|."
}

\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff \upper
    \new Staff \lower
  >>
  \layout {}
  \midi {}
}
