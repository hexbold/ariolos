\version "2.26.0"
\language "english"

\header {
  title = "Out of Order"
  tagline = ##f
}

% Notes about the piece.

mel.1  = { c''4 d''4 e''2 }
bass.1 = { c2        g,2  }

mel.2  = { g''2 e''2 }
bass.2 = { c1        }

words = \lyricmode { Sing a song, sing a song }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \bar "|." }

bassline = { \clef bass \key c \major \time 4/4 \bass.1 | \bass.2 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Voice" shortInstrumentName = "V." midiInstrument = "choir aahs" } \new Voice = "mel" \melody
    \new Lyrics \lyricsto "mel" \words
    \new Staff \with { instrumentName = "Cello" shortInstrumentName = "Vc." midiInstrument = "cello" } \bassline
  >>
  \layout {}
  \midi {}
}
