\version "2.26.0"
\language "english"
\header { title = "Turns" tagline = ##f }
% The four turns, above and below, beside the trill and the prall.
mel.1 = { c''4\turn c''4\reverseturn c''4\haydnturn c''4\slashturn }
mel.2 = { a'4_\turn a'4_\reverseturn a'4_\haydnturn a'4_\slashturn }
mel.3 = { c''2\trill c''2\prall }
mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \bar "|."
}
\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
