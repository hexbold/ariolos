\version "2.26.0"
\language "english"

\header {
  title = "Short voices"
  tagline = ##f
}

mel.1 = { << { g''1 } \\ { c''2 c''4 } >> }
mel.2 = { << { e''2 } \\ { g'4 } >> c''2 }
mel.3 = { << { g''1 } \\ { c''4 c''8 } >> }
mel.4 = { << { g''1 } \\ { \tuplet 3/2 { c''4 c''4 } c''2 } >> }
mel.5 = { << { g''1 } \\ { c''2 c''2 } >> }
mel.6 = { << { g''1 } \\ { c''4\< d''4\! } \\ { e'8 } >> }

mel = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
