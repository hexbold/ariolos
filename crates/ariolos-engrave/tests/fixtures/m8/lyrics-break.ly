\version "2.26.0"
\language "english"

\header { title = "Line breaks" tagline = ##f }

% Extenders over ties and hyphens at bar lines, so that some cross a line break.
mel.1 = { c''4 d''4 e''4 f''4~ }
mel.2 = { f''4 e''4 d''4 c''4 }
mel.3 = { c''4 d''4 e''4 f''4~ }
mel.4 = { f''4 e''4 d''4 c''4 }
mel.5 = { c''4 d''4 e''4 f''4~ }
mel.6 = { f''4 e''4 d''4 c''4 }
mel.7 = { c''4 d''4 e''4 f''4~ }
mel.8 = { f''4 e''4 d''4 c''4 }
mel.9 = { c''4 d''4 e''4 f''4~ }
mel.10 = { f''4 e''4 d''4 c''4 }
mel.11 = { c''4 d''4 e''4 f''4~ }
mel.12 = { f''4 e''4 d''4 c''4 }
mel.13 = { c''4 d''4 e''4 f''4~ }
mel.14 = { f''4 e''4 d''4 c''4 }
mel.15 = { c''4 d''4 e''4 f''4~ }
mel.16 = { f''4 e''4 d''4 c''4 }

verseOne = \lyricmode { la -- li -- la lu __ ri -- ta -- na -- la -- li -- la lu __ ri -- ta -- na -- la -- li -- la lu __ ri -- ta -- na -- la -- li -- la lu __ ri -- ta -- na -- la -- li -- la lu __ ri -- ta -- na -- la -- li -- la lu __ ri -- ta -- na -- la -- li -- la lu __ ri -- ta -- na -- la -- li -- la lu __ ri -- ta -- na }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \mel.9 | \mel.10 | \mel.11 | \mel.12 | \mel.13 | \mel.14 | \mel.15 | \mel.16 | \bar "|."
}

\score {
  <<
    \new Staff \with { midiInstrument = "voice oohs" } << \new Voice = "mel" \mel >>
    \new Lyrics \lyricsto "mel" \verseOne
  >>
  \layout {}
  \midi {}
}
