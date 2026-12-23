\version "2.26.0"
\language "english"

\header { title = "Marks Between Neighbouring Staves" tagline = ##f }

% The marks under one staff and the marks over the next stand in the same gap. Bass drum over
% cymbals: an accent under a down-stem tip and an accent over an up-stem tip, half a head apart
% in x. Violin 1 over violin 2: staccato dots, a dynamic and a hairpin under low notes, accents
% over high notes. The boxes of such marks keep the staff padding between them.

bd.1 = \drummode { bassdrum2-> r2 }
cy.1 = \drummode { cymc2-> r2 }
va.1 = { d'4-. d'4-. d'2\f }
vb.1 = { g''4-> g''4-> g''2-> }

bd.2 = \drummode { bassdrum4-> r4 bassdrum4-> r4 }
cy.2 = \drummode { cymc4-> r4 cymc4-> r4 }
va.2 = { d'4\p\< e'4 f'4 g'4\! }
vb.2 = { g''4 a''4-> g''4-> a''4 }

bassDrum = { \time 4/4 \bd.1 | \bd.2 | \bar "|." }
cymbals = { \time 4/4 \cy.1 | \cy.2 | \bar "|." }
violinOne = { \clef treble \key c \major \time 4/4 \va.1 | \va.2 | \bar "|." }
violinTwo = { \clef treble \key c \major \time 4/4 \vb.1 | \vb.2 | \bar "|." }

\score {
  <<
    \new DrumStaff \with { instrumentName = "Bass Drum" } \bassDrum
    \new DrumStaff \with { instrumentName = "Cymbals" } \cymbals
    \new Staff \with { instrumentName = "Violin 1" midiInstrument = "violin" } \violinOne
    \new Staff \with { instrumentName = "Violin 2" midiInstrument = "violin" } \violinTwo
  >>
  \layout {}
  \midi {}
}
