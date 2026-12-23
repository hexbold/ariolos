\version "2.26.0"
\language "english"

\header { title = "Long Words" tagline = ##f }

% Long syllables over short notes widen the spacing; quoted syllables; hyphens in tight gaps;
% a syllable on the last note of a bar next to one on the first note of the next.

mel.1 = { c''8 c''8 b'8 a'8 g'8 g'8 a'8 b'8 }
mel.2 = { c''16 c''16 d''16 d''16 e''8 e''8 d''4 r4 }
mel.3 = { g'8 a'8 b'8 c''8 d''8 c''8 b'8 a'8 }
mel.4 = { g'16 a'16 b'16 c''16 d''8 e''8 c''2 }

verseOne = \lyricmode {
  Strength -- ened through the wind -- swept "night's" bright
  "won't you" pass by "the gate" so qui -- et?
  Ex -- tra -- or -- di -- nar -- i -- ly thoughts
  stretched through straight -- for -- ward lands, home.
}

melody = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \bar "|."
}

\score {
  <<
    \new Staff \with { midiInstrument = "choir aahs" } << \new Voice = "melody" \melody >>
    \new Lyrics \lyricsto "melody" \verseOne
  >>
  \layout {}
  \midi {}
}
