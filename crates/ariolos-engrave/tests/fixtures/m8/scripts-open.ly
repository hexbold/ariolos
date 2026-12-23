\version "2.26.0"
\language "english"
\header { title = "Horn mutes" tagline = ##f }
% Open, half open and stopped (-+) on a horn.
mel.1 = { c''4-+ c''4\halfopen c''4\open r4 }
mel.2 = { g'2-+ g'2\open }
mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}
\score {
  \new Staff \with { midiInstrument = "french horn" } \mel
  \layout {}
  \midi {}
}
