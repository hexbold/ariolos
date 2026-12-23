\version "2.26.0"
\language "english"

\header { title = "Nested three deep" tagline = ##f }

% Three repeats with endings, each in the repeated music of the next: each level's endings
% meet the next level's at one bar line and stand a row higher.
mel.1 = { c''1 }
mel.2 = { d''1 }
mel.3 = { e''1 }
mel.4 = { f''1 }
mel.5 = { g''1 }
mel.6 = { a''1 }
mel.7 = { b''1 }
mel.8 = { c'''1 }
mel.9 = { d'''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \repeat volta 2 { \mel.1 | \repeat volta 2 { \mel.2 | \repeat volta 2 { \mel.3 | } \alternative { { \mel.4 | } { \mel.5 | } } } \alternative { { \mel.6 | } { \mel.7 | } } } \alternative { { \mel.8 | } { \mel.9 | } } \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
