\version "2.26.0"
\language "english"

\header { title = "Voices With Spacers" tagline = ##f }

% Voices in a bar that stop or start inside it (spacers), a rest in one voice, three voices.

mel.1 = { << { e''2 d''2 } \\ { c''4 b'4 s2 } >> }
mel.2 = { << { s2 g''4 f''4 } \\ { c''2 b'2 } >> }
mel.3 = { << { e''4 f''4 g''2 } \\ { c''4 r4 b'2 } >> }
mel.4 = { << { e''2 s2 } \\ { g'2 s2 } \\ { c''2 s2 } >> }
mel.5 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
