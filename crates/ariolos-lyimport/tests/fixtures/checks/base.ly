\version "2.26.0"
\language "english"

\header { title = "Checks" tagline = ##f }

% The strict base of the check tests: a sung line with lyrics over a piano with two voices in
% the right hand and a tie in the left. Each test changes one thing.

voice.1 = { c''4\p d''4 e''4 f''4 }
upper.1 = { << { e''2 d''2 } \\ { c''4 b'4 g'2 } >> }
lower.1 = { c2~ c2 }

voice.2 = { g''2( e''2) }
upper.2 = { c''1 }
lower.2 = { c1 }

words = \lyricmode { Sing a -- long now ah }

voice = {
  \clef treble \key c \major \time 4/4 \tempo 4 = 72
  \voice.1 | \voice.2 | \bar "|."
}
upper = {
  \clef treble \key c \major \time 4/4
  \upper.1 | \upper.2 | \bar "|."
}
lower = {
  \clef bass \key c \major \time 4/4
  \lower.1 | \lower.2 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Voice" shortInstrumentName = "V." midiInstrument = "choir aahs" } << \new Voice = "voice" \voice >>
    \new Lyrics \lyricsto "voice" \words
    \new PianoStaff \with { instrumentName = "Piano" shortInstrumentName = "Pno." midiInstrument = "acoustic grand" } <<
      \new Staff \upper
      \new Staff \lower
    >>
  >>
  \layout {}
  \midi {}
}
