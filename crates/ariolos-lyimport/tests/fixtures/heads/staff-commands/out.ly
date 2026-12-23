\version "2.26.0"
\language "english"

\header {
  title = "Staff Commands"
  tagline = ##f
}

sop.1 = { a'4 bf'4 c''2 }
alt.1 = { f'2      e'2  }
bas.1 = { f2       c2   }

sop.2 = { a'1 }
alt.2 = { f'1 }
bas.2 = { f,1 }

sop = {
  \voiceOne \clef treble \key f \major \time 4/4 \tempo "Allegro moderato" 4 = 88
  \sop.1 | \sop.2 | \bar "|."
}

alt = { \voiceTwo \clef treble \key f \major \time 4/4 \alt.1 | \alt.2 | \bar "|." }

bas = { \clef bass \key f \major \time 4/4 \bas.1 | \bas.2 | \bar "|." }

\score {
  \new PianoStaff \with { instrumentName = "Piano" shortInstrumentName = "Pno." midiInstrument = "acoustic grand" } <<
    \new Staff = "upper" <<
      \new Voice = "sop" \sop
      \new Voice = "alt" \alt
    >>
    \new Staff = "lower" \bas
  >>
  \layout {}
  \midi {}
}
