\version "2.26.0"
\language "english"
\header { title = "Verse labels inside a line" tagline = ##f }

mel.1 = { c'4 e'4 g'4 e'4 }
mel.2 = { c'4 e'4 g'4 c''4 }
verseOne = \lyricmode { One two \set stanza = "2." Three four five six \set Lyrics.stanza = "10." Seven eight }
melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \bar "|." }
\score {
  <<
    \new Staff \with { instrumentName = "Soprano" shortInstrumentName = "S." midiInstrument = "choir aahs" } << \new Voice = "melody" \melody >>
    \new Lyrics \lyricsto "melody" \verseOne
  >>
  \layout {}
  \midi {}
}
