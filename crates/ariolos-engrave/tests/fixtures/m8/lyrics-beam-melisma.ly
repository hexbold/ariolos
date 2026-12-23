\version "2.26.0"
\language "english"
\header { title = "Manual beams and lyric melismata" tagline = ##f }

mel.1 = { c''8[ d''8 e''8 f''8] g''8 a''8 b''8 c'''8 }
mel.2 = { \autoBeamOff c''8[ d''8 e''8 f''8] g''8 a''8 b''8 c'''8 }

verseOne = \lyricmode { \set stanza = "1." one two three four five six seven eight nine __ ten last words end }
verseTwo = \lyricmode { \set stanza = "2." \set ignoreMelismata = ##t one two three four five six seven eight nine ten last words sing this line end }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \bar "|." }
\score {
  <<
    \new Staff \with { midiInstrument = "choir aahs" } << \new Voice = "melody" \melody >>
    \new Lyrics \lyricsto "melody" \verseOne
    \new Lyrics \lyricsto "melody" \verseTwo
  >>
  \layout {}
  \midi {}
}
