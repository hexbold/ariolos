\version "2.26.0"
\language "english"

\header { title = "A Dot Before The Next Note's Sign" tagline = ##f }

% Bar 2: the harp rests through the first beat while the horn holds a dotted quarter whose dot
% stands before the sharp of the next note. The dot keeps white before the sharp, and on a
% compressed line that beat gives up its white only, like every other gap.

hn.1 = { e''4. ds''4. cs''4. b'4. }
hp.1 = { e'16 gs'16 b'16 e''16 gs''16 b''16 e'16 gs'16 b'16 e''16 gs''16 b''16 e'16 gs'16 b'16 e''16 gs''16 b''16 e'16 gs'16 b'16 e''16 gs''16 b''16 }

hn.2 = { c''4. cs''4. b'4. a'4. }
hp.2 = { r4. e'16 a'16 cs''16 e''16 a''16 cs'''16 b16 ds'16 fs'16 a'16 b'16 ds''16 a''16 fs''16 ds''16 b'16 a'16 fs'16 }

hn.3 = { gs'1. }
hp.3 = { e'1. }

horn = { \clef treble \key e \major \time 12/8 \hn.1 | \hn.2 | \hn.3 | \bar "|." }
harp = { \clef treble \key e \major \time 12/8 \hp.1 | \hp.2 | \hp.3 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Horn" midiInstrument = "french horn" } \horn
    \new Staff \with { instrumentName = "Harp" midiInstrument = "orchestral harp" } \harp
  >>
  \layout {}
  \midi {}
}
