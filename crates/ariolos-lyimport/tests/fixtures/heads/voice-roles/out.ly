\version "2.26.0"
\language "english"

\header {
  title = "Voice Roles in the Score"
  tagline = ##f
}

% the role of the lower voice stands after this helper

sop.1 = { a'4 bf'4 c''2 }
alt.1 = { f'2      e'2  }

sop.2 = { a'1 }
alt.2 = { f'1 }

sop = { \voiceOne \clef treble \key f \major \time 4/4 \tempo 4 = 72 \sop.1 | \sop.2 | \bar "|." }

alt = {
  % the lower voice
  \voiceTwo \clef treble \key f \major \time 4/4
  \alt.1 | \alt.2 | \bar "|."
}

\score {
  \new Staff \with { instrumentName = "Voices" shortInstrumentName = "V." midiInstrument = "choir aahs" } <<
    \new Voice = "sop" \sop
    \new Voice = "alt" \alt
  >>
  \layout {}
  \midi {}
}
