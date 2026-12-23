\version "2.26.0"
\language "english"

\header { title = "Independent verse melismata" tagline = ##f }

mel.1 = { c''4~ c''4 d''4( e''4) }
mel.2 = { \autoBeamOff f''8[ g''8 a''8 b''8] c'''4 b''4 }
mel.3 = { a''4( g''4) f''4 e''4 }

verseOne = \lyricmode { \set stanza = "1." \set ignoreMelismata = ##t one two three four five six seven eight nine ten sing this line end }
verseTwo = \lyricmode { \set stanza = "2." \set ignoreMelismata = ##t one \set ignoreMelismata = ##f two three four __ five six seven eight nine }
verseThree = \lyricmode { \set stanza = "3." \set Lyrics.ignoreMelismata = ##t one _ \unset Lyrics.ignoreMelismata three four __ five six seven eight nine }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | \bar "|." }

\score {
  <<
    \new Staff \with { midiInstrument = "voice oohs" } << \new Voice = "melody" \melody >>
    \new Lyrics \lyricsto "melody" \verseOne
    \new Lyrics \lyricsto "melody" \verseTwo
    \new Lyrics \lyricsto "melody" \verseThree
  >>
  \layout {}
  \midi {}
}
