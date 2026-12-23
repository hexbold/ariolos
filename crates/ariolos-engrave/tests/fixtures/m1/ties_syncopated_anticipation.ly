\version "2.26.0"
\language "english"

\header { title = "Syncopated Ties" tagline = ##f }

% Ties inside and across bars, a 2/4 bar at the end.

mel.1 = { r8 c''8~ c''4 e''8 d''8~ d''4 }
mel.2 = { a'4 g'8 a'8~ a'8 g'8 b'8 c''8~ }
mel.3 = { c''2. e''8 d''8~ }
mel.4 = { d''4 c''4 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \time 2/4 \mel.4 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
