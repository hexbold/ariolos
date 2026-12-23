\version "2.26.0"
\language "english"

\header { title = "Forced Sides" tagline = ##f }

% Articulations and texts on a forced side, fingerings in a chord, an eighth-note tempo.

mel.1 = { c''4_. e''4_> g'4^- b'4^. }
mel.2 = { a'8_. b'8_. c''8^> d''8^> e''4_^ f''4^_ }
mel.3 = { g'4_"arco" a'4^"pizz." <c' e' g'>4-1 <d'-1 f'-3 a'-5>4 }
mel.4 = { c''2_! e''2^! }
mel.5 = { c''4.\fermata d''8_\fermata e''2 }

mel = {
  \clef treble \key c \major \time 4/4 \tempo "Adagio" 8 = 112
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
