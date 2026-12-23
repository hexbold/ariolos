\version "2.24.0"
\language "english"
\header { title = "Books" tagline = ##f }
vn.1 = { c''4 d'' e'' f'' }
vn = { \clef treble \key c \major \time 4/4 \vn.1 | }
vc.1 = { c4 d e f }
vc = { \clef bass \key c \major \time 4/4 \vc.1 | }
\book {
  \bookOutputName "Full"
  \score { << \new Staff \with { midiInstrument = "violin" } \vn \new Staff \with { midiInstrument = "cello" } \vc >> \layout { } \midi { } }
}
\book {
  \bookOutputSuffix "violin"
  \score { \new Staff { \vn \bar "||" g''1^"Cadenza: only in the part" \bar "|." } \layout { } }
}
