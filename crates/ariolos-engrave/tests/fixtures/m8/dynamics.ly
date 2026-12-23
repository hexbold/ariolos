\version "2.26.0"
\language "english"

\header { title = "Dynamics" tagline = ##f }

% Every dynamic strict notation writes, one per note.
mel.1 = { c''4\ppppp c''4\pppp c''4\ppp c''4\pp }
mel.2 = { c''4\p c''4\mp c''4\mf c''4\f }
mel.3 = { c''4\ff c''4\fff c''4\ffff c''4\fffff }
mel.4 = { c''4\fp c''4\sf c''4\sfp c''4\sfz }
mel.5 = { c''4\fz c''4\rfz c''4\n r4 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
