\version "2.26.0"
\language "english"

\header { title = "Slurs and Ties" tagline = ##f }

% Slurs that meet ties: a tie into the slur's first note, a tie out of its last note, ties inside, slurs after grace notes.

mel.1 = { d''4~ d''8( e''8 f''8 e''8 d''8 c''8) }
mel.2 = { g'4( a'4 b'4~ b'4) }
mel.3 = { e'2~ e'8( f'8 g'8 a'8) }
mel.4 = { c''4( d''4~ d''4 e''4) }
mel.5 = { a'2( g'4 f'4~ }
mel.6 = { f'4) e'4( d'2) }
mel.7 = { \acciaccatura { d''8 } c''4( b'4) \appoggiatura { e''8 } d''2 }
mel.8 = { f''4~ f''8( e''8 d''4~ d''8) r8 }
mel.9 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \mel.9 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
