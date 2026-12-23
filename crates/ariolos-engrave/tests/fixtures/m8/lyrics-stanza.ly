\version "2.26.0"
\language "english"

\header { title = "Song" tagline = ##f }

mel.1 = { c''4 d''4 e''4( f''4) }
mel.2 = { g''2~ g''4 a''4 }
mel.3 = { g''2 r2 }

verseOne = \lyricmode { \set stanza = "1." Twin -- kle twin __ "lit-" tle _ }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | \bar "|." }

\score {
  <<
    \new Staff \with { midiInstrument = "voice oohs" } << \new Voice = "melody" \melody >>
    \new Lyrics \lyricsto "melody" \verseOne
  >>
  \layout {}
  \midi {}
}
