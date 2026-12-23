% expect: drums.voice
% what: Voice
\version "2.26.0"
\language "english"

\header { title = "drum-named-voice" tagline = ##f }

% A drum stream in a named voice.

dr.1 = \drummode { bd4 sn4 bd4 sn4 }
dr.2 = \drummode { bd1 }

drumsPart = {
  \time 4/4
  \dr.1 | \dr.2 | \bar "|."
}

\score {
  \new DrumStaff \with { instrumentName = "Drums" } << \new Voice = "kit" \drumsPart >>
  \layout {}
  \midi {}
}
