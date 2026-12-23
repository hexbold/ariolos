\version "2.26.0"
\language "english"

\header { title = "A Long Beat Beside Beats Of Sixteenths" tagline = ##f }

% Known gap: a beat of one dotted quarter beside beats
% of six sixteenths is narrow. The fixed duration table gives the dotted quarter 3.85 staff
% spaces and each sixteenth 2.1, so on a natural line the beat is 0.32 of a beat of
% sixteenths (bar 3, 4.1 spaces); LilyPond, which spaces from the piece's commonest shortest
% note, gives 0.36 on one line. Squeezed, both give about a third. The dot keeps its white
% before the next sharp (m4/spacing-dot-before-sign.ly).

% Bar 2: the harp rests through the first beat (as in the score the case comes from).
% Bar 3: the harp plays there, and the beat gets the same space: the rest is not the cause.

hn.1 = { e''4. ds''4. cs''4. b'4. }
hp.1 = { e'16 gs'16 b'16 e''16 gs''16 b''16 e'16 gs'16 b'16 e''16 gs''16 b''16 e'16 gs'16 b'16 e''16 gs''16 b''16 e'16 gs'16 b'16 e''16 gs''16 b''16 }

hn.2 = { c''4.( cs''4. b'4. a'4.) }
hp.2 = { r4. e'16 a'16 cs''16 e''16 a''16 cs'''16 b16 ds'16 fs'16 a'16 b'16 ds''16 a''16 fs''16 ds''16 b'16 a'16 fs'16 }

hn.3 = { c''4.( cs''4. b'4. a'4.) }
hp.3 = { b4. e'16 a'16 cs''16 e''16 a''16 cs'''16 b16 ds'16 fs'16 a'16 b'16 ds''16 a''16 fs''16 ds''16 b'16 a'16 fs'16 }

hn.4 = { gs'1. }
hp.4 = { e'1. }

horn = { \clef treble \key e \major \time 12/8 \hn.1 | \hn.2 | \hn.3 | \hn.4 | \bar "|." }
harp = { \clef treble \key e \major \time 12/8 \hp.1 | \hp.2 | \hp.3 | \hp.4 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Horn" midiInstrument = "french horn" } \horn
    \new Staff \with { instrumentName = "Harp" midiInstrument = "orchestral harp" } \harp
  >>
  \layout {}
  \midi {}
}
