\version "2.26.0"
\language "english"

\header {
  title = "Music in the Score"
  tagline = ##f
}

violin.1 = { d''4 e''4 fs''4 }
viola.1  = { a'2       d'4   }
cello.1  = { d2.             }

violin.2 = { a''2. }
viola.2  = { cs'2. }
cello.2  = { a,2.  }

violin = { \clef treble \key d \major \time 3/4 \violin.1 | \violin.2 | \bar "|." }

viola = { \clef alto \key d \major \time 3/4 \viola.1 | \viola.2 | \bar "|." }

cello = { \clef bass \key d \major \time 3/4 \cello.1 | \cello.2 | \bar "|." }

\score {
  <<
    \new Staff = "violin" \with { instrumentName = "Violin" shortInstrumentName = "Vn." midiInstrument = "violin" } \violin
    \new Staff \with { instrumentName = "Viola" shortInstrumentName = "Va." midiInstrument = "viola" } \viola
    \new Staff \with { instrumentName = "Cello" shortInstrumentName = "Vc." midiInstrument = "cello" } \cello
  >>
  \layout {}
  \midi {}
}
