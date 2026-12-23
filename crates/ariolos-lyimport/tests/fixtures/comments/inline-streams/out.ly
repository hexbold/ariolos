\version "2.26.0"
\language "english"

\header {
  title = "Inline Streams"
  tagline = ##f
}

% C major: I (theme)
% [bassline] C major: I
melody.1   = { c''4 d''4 e''4 f''4 }
bassline.1 = { c2        g,2       }

% G major: V
melody.2   = { g''1 }
bassline.2 = { g,1  }

% C major: I
% [bassline] walking down to the end
melody.3   = { c''1 }
bassline.3 = { c1   }

melody = { \clef treble \key c \major \time 4/4 \melody.1 | \melody.2 | \melody.3 | \bar "|." }

bassline = { \clef bass \key c \major \time 4/4 \bassline.1 | \bassline.2 | \bassline.3 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } \melody
    \new Staff \with { instrumentName = "Cello" shortInstrumentName = "Vc." midiInstrument = "cello" } \bassline
  >>
  \layout {}
  \midi {}
}
