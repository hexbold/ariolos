\version "2.26.0"
\language "english"

\header {
  title = "Line Comments"
  tagline = ##f
}

mel.1 = { c''4 d''4 e''4 f''4 }
mel.2 = { g''2 g''2 }
mel.3 = { a''4 g''4 f''4 e''4 }
mel.4 = { d''1 }
mel.5 = { c''1 }

bass.1 = { c1 }
bass.2 = { g,1 }
bass.3 = { f,1 }
bass.4 = { g,1 }
bass.5 = { c1 }

leadWords = \lyricmode {
  Sing a song of sum -- mer   % intro
  the sun is so high,         % verse
  the sea is blue, come home. % verse again
}

melody = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 |                    % intro
  \mel.3 | \mel.4 |                    % verse
  \mel.3 | \mel.4 | \mel.5 |           % verse again, then the end
  \bar "|."
}

bassline = {
  \clef bass \key c \major \time 4/4
  \bass.1 | \bass.2 |                  % intro
  \repeat unfold 2 { \bass.3 | \bass.4 | } % verse twice
  \bass.5 |
  \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Voice" shortInstrumentName = "V." midiInstrument = "choir aahs" } \new Voice = "lead" \melody % the tune
    \new Lyrics \lyricsto "lead" \leadWords
    \new Staff \with { instrumentName = "Cello" shortInstrumentName = "Vc." midiInstrument = "cello" } \bassline
  >>
  \layout {}
  \midi {}
}
