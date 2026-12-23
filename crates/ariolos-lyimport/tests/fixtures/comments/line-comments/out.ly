\version "2.26.0"
\language "english"

\header {
  title = "Line Comments"
  tagline = ##f
}

mel.1  = { c''4 d''4 e''4 f''4 }
bass.1 = { c1                  }

mel.2  = { g''2 g''2 }
bass.2 = { g,1       }

mel.3  = { a''4 g''4 f''4 e''4 }
bass.3 = { f,1                 }

mel.4  = { d''1 }
bass.4 = { g,1  }

mel.5  = { a''4 g''4 f''4 e''4 }
bass.5 = { f,1                 }

mel.6  = { d''1 }
bass.6 = { g,1  }

mel.7  = { c''1 }
bass.7 = { c1   }

leadWords = \lyricmode {
  % intro
  Sing a song of sum -- mer
  % verse
  the sun is so high,
  % verse again
  the sea is blue, come home.
}

melody = {
  % intro
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 |
  % verse
  \mel.3 | \mel.4 |
  % verse again, then the end
  \mel.5 | \mel.6 | \mel.7 | \bar "|."
}

bassline = {
  % intro
  \clef bass \key c \major \time 4/4
  \bass.1 | \bass.2 |
  % verse twice
  \bass.3 | \bass.4 | \bass.5 | \bass.6 |
  \bass.7 | \bar "|."
}

\score {
  <<
    % the tune
    \new Staff \with { instrumentName = "Voice" shortInstrumentName = "V." midiInstrument = "choir aahs" } \new Voice = "lead" \melody
    \new Lyrics \lyricsto "lead" \leadWords
    \new Staff \with { instrumentName = "Cello" shortInstrumentName = "Vc." midiInstrument = "cello" } \bassline
  >>
  \layout {}
  \midi {}
}
