\version "2.26.0"
\language "english"

\header {
  title = "Added Lyrics"
  tagline = ##f
}

mel.1 = { c''4 d''4 e''4( f''4) }
alt.1 = { a'4  b'4  c''2        }

mel.2 = { g''2 e''2 }
alt.2 = { b'2  c''2 }

verseOne = \lyricmode { Sing a long now ah }

melodyWords = \lyricmode { Hum a hum hum hum }

lowWords = \lyricmode { Ah -- ah ah oh oh }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \bar "|." }

alto = { \clef treble \key c \major \time 4/4 \alt.1 | \alt.2 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Soprano" midiInstrument = "choir aahs" } <<
      \new Voice = "melody" \melody
    >>
    \new Lyrics \lyricsto "melody" \verseOne
    \new Lyrics \lyricsto "melody" \melodyWords
    \new Staff \with { instrumentName = "Alto" midiInstrument = "choir aahs" } \new Voice = "low" \alto
    \new Lyrics \lyricsto "low" \lowWords
  >>
  \layout {}
  \midi {}
}
