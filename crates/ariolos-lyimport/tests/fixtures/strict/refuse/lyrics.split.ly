\version "2.26.0"
\language "english"
\header { title = "T" tagline = ##f }
v.1 = { c''4 d''8( e'' f''2) }
v.2 = { << { g''4( a'' b'' c''') } \\ { e''1 } >> }
v.3 = { d''1 }
vWords = \lyricmode { one two three four five }
v = { \clef treble \key c \major \time 4/4 \v.1 | \v.2 | \v.3 | }
\score {
  <<
    \new Staff \with { midiInstrument = "acoustic grand" } \new Voice = "v" \v
    \new Lyrics \lyricsto "v" \vWords
  >>
  \layout { } \midi { }
}
