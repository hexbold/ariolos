\version "2.26.0"
\language "english"

\header { title = "Stem Zigzag" tagline = ##f }

% Opposite stems next to each other: an up stem before a down stem gets a little more room,
% a down stem before an up stem a little less; same directions and beamed groups stay even.

mel.1 = { e'4 c''4 e'4 c''4 }
mel.2 = { c''4 e'4 c''4 e'4 }
mel.3 = { e'4 f'4 g'4 a'4 }
mel.4 = { d'8 b'8 e'8 c''8 f'8 d''8 g'8 e''8 }
mel.5 = { e'4 c''8 e'8 c''2 }
mel.6 = { g'2 c''2 }
mel.7 = { c''2 g'2 }
mel.8 = { e'1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
