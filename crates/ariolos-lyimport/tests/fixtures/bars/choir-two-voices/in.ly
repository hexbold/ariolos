\version "2.24.0"
\language "english"

\header { title = "Shared Helper in Two Voices" }

% Key and meter stand in a helper that each voice plays beside its notes.
meterAndKey = { \key f \major \time 4/4 }

highNotes = \relative c'' { a4 a g g | f1 \bar "|." }
lowNotes = \relative c' { f4 f e e | c1 }

highWords = \lyricmode { Sing a long now ah }

\score {
  \new ChoirStaff <<
    \new Staff = "choir" \with { instrumentName = "Choir" } <<
      \new Voice = "high" { \voiceOne << \meterAndKey \highNotes >> }
      \new Voice = "low" { \voiceTwo << \meterAndKey \lowNotes >> }
    >>
    \new Lyrics \lyricsto "high" \highWords
  >>
  \layout { }
  \midi { }
}
