\version "2.26.0"
\language "english"

\header {
  title = "Shared Helper in Two Voices"
  tagline = ##f
}

% Key and meter stand in a helper that each voice plays beside its notes.

highNotes.1 = { a'4 a'4 g'4 g'4 }
lowNotes.1  = { f'4 f'4 e'4 e'4 }

highNotes.2 = { f'1 }
lowNotes.2  = { c'1 }

highWords = \lyricmode { Sing a long now ah }

highNotes = { \voiceOne \clef treble \key f \major \time 4/4 \highNotes.1 | \highNotes.2 | \bar "|." }

lowNotes = { \voiceTwo \clef treble \key f \major \time 4/4 \lowNotes.1 | \lowNotes.2 | \bar "|." }

\score {
  \new ChoirStaff <<
    \new Staff = "choir" \with { instrumentName = "Choir" midiInstrument = "acoustic grand" } <<
      \new Voice = "high" \highNotes
      \new Voice = "low" \lowNotes
    >>
    \new Lyrics \lyricsto "high" \highWords
  >>
  \layout {}
  \midi {}
}
