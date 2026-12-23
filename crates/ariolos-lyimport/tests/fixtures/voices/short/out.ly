\version "2.26.0"
\language "english"

\header {
  title = "Short voices"
  tagline = ##f
}

mel.1 = { << { g''1 } \\ { c''2 c''4 s4 } >> }

mel.2 = { << { e''2 } \\ { g'4 s4 } >> c''2 }

mel.3 = { << { g''1 } \\ { c''4 c''8 s2 s8 } >> }

mel.4 = { << { g''1 } \\ { \tuplet 3/2 { c''4 c''4 } c''2 s1*1/6 } >> }

mel.5 = { << { g''1 } \\ { c''2 c''2 } >> }

mel.6 = { << { g''1 } \\ { c''4\< d''4\! s2 } \\ { e'8 s2 s4 s8 } >> }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 |
  \mel.5 | \mel.6 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
