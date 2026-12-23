\version "2.26.0"
\language "english"

\header {
  title = "Endings Inside the Repeat"
  tagline = ##f
}

up.1 = { c''2 d''2 }
lo.1 = { c'2  b2   }

up.2 = { e''2 d''2 }
lo.2 = { c'2  g2   }

up.3 = { c''1 }
lo.3 = { c'1  }

up.4 = { g'1 }
lo.4 = { b1  }

up.5 = { c''1 }
lo.5 = { c'1  }

up = {
  \clef treble \key c \major \time 4/4
  \repeat volta 2 { \up.1 | \up.2 | } \alternative {
    {
      % back to the start
      \up.3 |
    }
    {
      % on to the end
      \up.4 |
    }
  }
  % after the endings
  \up.5 | \bar "|."
}

lo = {
  \clef bass \key c \major \time 4/4
  \repeat volta 2 { \lo.1 | \lo.2 | } \alternative { { \lo.3 | } { \lo.4 | } }
  \lo.5 | \bar "|."
}

\score {
  \new PianoStaff \with { instrumentName = "Piano" shortInstrumentName = "Pno." midiInstrument = "acoustic grand" } <<
    \new Staff = "upper" \up
    \new Staff = "lower" \lo
  >>
  \layout {}
  \midi {}
}
