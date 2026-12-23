\version "2.26.0"
\language "english"

\header {
  title = "Generic"
  tagline = ##f
}

melody.0   = { d''4 }
bassline.0 = { r4   }

melody.1   = { g''4 fs''8( e''8) d''4 }
bassline.1 = { g,2.                   }

melody.2   = { \grace { c''16 } b'2 a'4~ }
bassline.2 = { d2                   c4   }

melody.3   = { a'2 d''4 }
bassline.3 = { d2.      }

melody.4   = { a'2. }
bassline.4 = { d,2. }

melody.5   = { << { b'4 c''4 } \\ { g2 } >> }
bassline.5 = { g,2                          }

melody.6   = { << { d''2~ } \\ { \tuplet 3/2 { a8 b8 c'8 } d'4 } >> }
bassline.6 = { fs,2                                                 }

melody.7   = { << { d''4 c''4 } \\ { g4 a4 } >> }
bassline.7 = { e,4 d,4                          }

melody.8   = { r8 fs8 e8 d8 }
bassline.8 = { a,2          }

melody.9   = { cs2 }
bassline.9 = { d,2 }

melody = {
  \clef treble \key g \major \time 3/4 \partial 4
  \melody.0 |
  \repeat volta 2 { \melody.1 | \melody.2 | } \alternative { { \melody.3 | } { \melody.4 | } }
  \bar "||" \time 2/4
  \melody.5 | \melody.6 | \melody.7 | \key d \major \melody.8 |
  \melody.9 | \bar "|."
}

bassline = {
  \clef bass \key g \major \time 3/4 \partial 4
  \bassline.0 |
  \repeat volta 2 { \bassline.1 | \bassline.2 | } \alternative {
    { \bassline.3 | }
    { \bassline.4 | }
  }
  \bar "||" \time 2/4
  \bassline.5 | \bassline.6 | \bassline.7 | \key d \major \bassline.8 |
  \bassline.9 | \bar "|."
}

\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff \melody
    \new Staff \bassline
  >>
  \layout {}
  \midi {}
}
