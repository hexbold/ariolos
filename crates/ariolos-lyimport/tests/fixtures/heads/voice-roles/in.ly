\version "2.26.0"
\language "english"

\header { title = "Voice Roles in the Score" tagline = ##f }

% the role of the lower voice stands after this helper
global = { \key f \major \time 4/4 }

sop.1 = { a'4 bf'4 c''2 }
alt.1 = { f'2 e'2 }
sop.2 = { a'1 }
alt.2 = { f'1 }

sop = { \sop.1 | \sop.2 | \bar "|." }
alt = {
  % the lower voice
  \alt.1 | \alt.2 |
}

\score {
  \new Staff \with { instrumentName = "Voices" shortInstrumentName = "V." midiInstrument = "choir aahs" } {
    \clef treble \key f \major \time 4/4 \tempo 4 = 72
    <<
      \new Voice = "sop" { \voiceOne \sop }
      \new Voice = "alt" { \global \voiceTwo \alt }
    >>
  }
  \layout {}
  \midi {}
}
