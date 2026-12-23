\version "2.26.0"
\language "english"
\header { title = "New scripts" tagline = ##f }
% The ornaments of wave E1a on neighbouring notes, above (their side) and forced below.
mel.1 = { c''4\prallup c''4\pralldown c''4\upprall c''4\downprall }
mel.2 = { c''4\upmordent c''4\downmordent c''4\lineprall c''4\prallmordent }
mel.3 = { c''4\prallprall c''4\prallprall c''4\haydnturn c''4\slashturn }
mel.4 = { a'4_\prallup a'4_\pralldown a'4_\upprall a'4_\downprall }
mel.5 = { a'4_\upmordent a'4_\downmordent a'4_\lineprall a'4_\prallmordent }
mel.6 = { a'4_\prallprall a'4_\prallprall a'4_\haydnturn a'4_\slashturn }
mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \bar "|."
}
\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
