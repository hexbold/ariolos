\version "2.26.0"
\language "english"

\header {
  title = "Added Lyrics"
  tagline = ##f
}

mel.1 = { c''4 d''4 e''4( f''4) }
mel.2 = { g''2 e''2 }
alt.1 = { a'4 b'4 c''2 }
alt.2 = { b'2 c''2 }

verseOne = \lyricmode { Sing a long now ah }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \bar "|." }

alto = { \clef treble \key c \major \time 4/4 \alt.1 | \alt.2 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Soprano" midiInstrument = "choir aahs" } \melody
    \addlyrics \verseOne
    \addlyrics { Hum a hum hum hum }
    \new Staff \with { instrumentName = "Alto" midiInstrument = "choir aahs" } \new Voice = "low" \alto
    \addlyrics { Ah -- ah ah oh oh }
  >>
  \layout {}
  \midi {}
}
