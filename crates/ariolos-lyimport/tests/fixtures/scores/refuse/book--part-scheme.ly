\version "2.24.0"
\language "english"
\header { title = "Books" tagline = ##f }
vn.1 = { c''1 }
vn = { \clef treble \key c \major \time 4/4 \vn.1 | }
vc.1 = { c1 }
vc = { \clef bass \key c \major \time 4/4 \vc.1 | }
\book {
  \bookOutputSuffix "violin"
  \score { \new Staff { #(ly:parser-define! 'vn #{ { \clef treble \key c \major \time 4/4 g''1 | } #}) \vn } \layout { } }
}
\book {
  \bookOutputName "Full"
  \score { << \new Staff \with { midiInstrument = "violin" } \vn \new Staff \with { midiInstrument = "cello" } \vc >> \layout { } \midi { } }
}
