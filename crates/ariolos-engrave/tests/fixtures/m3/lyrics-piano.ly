\version "2.26.0"
\language "english"

\header { title = "Evening Song" tagline = ##f }

% A song with piano: dynamics and a hairpin on the voice (above the staff, clear of the words),
% lyrics between the voice and the piano, a low note pushing the words down.

mel.1 = { r2 r4 d'4\mp }
upper.1 = { <b d' g'>2\p <b d' g'>2 }
lower.1 = { g,2 d2 }

mel.2 = { g'4 g'8 a'8 b'4\< c''8 d''8 }
upper.2 = { <b d' g'>2 <c' e' g'>2 }
lower.2 = { g,2 c2 }

mel.3 = { e''4\f d''8 c''8 b'4( a'4) }
upper.3 = { <c' e' a'>2 <a d' fs'>2 }
lower.3 = { a,2 d2 }

mel.4 = { g'2\> r4 b8\! d'8 }
upper.4 = { <b d' g'>1 }
lower.4 = { g,2 g,4 b,4 }

mel.5 = { g'4\p fs'8 e'8 d'4 c'4 }
upper.5 = { <b d' g'>2 <a c' fs'>2 }
lower.5 = { e,2 d,2 }

mel.6 = { b2. r4 }
upper.6 = { <g b d'>1 }
lower.6 = { g,1 }

verseOne = \lyricmode {
  The
  light is fad -- ing, slow -- ly
  o -- ver the hill, __
  and now the
  dark comes in soft -- ly,
  home.
}

melody = {
  \clef treble \key g \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \bar "|."
}
upperStaff = {
  \clef treble \key g \major \time 4/4
  \upper.1 | \upper.2 | \upper.3 | \upper.4 | \upper.5 | \upper.6 | \bar "|."
}
lowerStaff = {
  \clef bass \key g \major \time 4/4
  \lower.1 | \lower.2 | \lower.3 | \lower.4 | \lower.5 | \lower.6 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Voice" shortInstrumentName = "V." midiInstrument = "choir aahs" }
      << \new Voice = "melody" \melody >>
    \new Lyrics \lyricsto "melody" \verseOne
    \new PianoStaff \with { instrumentName = "Piano" shortInstrumentName = "Pno." midiInstrument = "acoustic grand" } <<
      \new Staff \upperStaff
      \new Staff \lowerStaff
    >>
  >>
  \layout {}
  \midi {}
}
