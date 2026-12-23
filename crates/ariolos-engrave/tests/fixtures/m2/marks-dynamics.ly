\version "2.26.0"
\language "english"

\header { title = "Dynamics" tagline = ##f }

% Dynamics on uneven note heights (LilyPond's staircase), combined dynamics, two voices on one staff.

mel.1 = { c'4\p a4\f e'4\mp g4\ff }
alt.1 = { s1 }
mel.2 = { c'4\fp e'4 g'4\sf c''4\sfz }
alt.2 = { s1 }
mel.3 = { e''2\pp g'2\mf }
alt.3 = { c''2\p e'2\f }
mel.4 = { d''4\ppp f'4 b'4\fff g'4 }
alt.4 = { b'2\mp d'2 }

mel = {
  \voiceOne \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \bar "|."
}
alt = {
  \voiceTwo \clef treble \key c \major \time 4/4
  \alt.1 | \alt.2 | \alt.3 | \alt.4 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } << \new Voice = "mel" \mel \new Voice = "alt" \alt >>
  \layout {}
  \midi {}
}
