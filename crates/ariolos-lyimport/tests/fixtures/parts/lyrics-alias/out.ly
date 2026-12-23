\version "2.26.0"
\language "english"

\header {
  title = "Lyric Alias"
  tagline = ##f
}

sop.1 = { c''4 d''4 e''2 }
alt.1 = { a'4  b'4  c''2 }

sop.2 = { g''2 e''2 }
alt.2 = { e'2  c'2  }

sopWords = \lyricmode { Sing a long now ah }

% The alto sings the soprano's words.
sop = { \clef treble \key c \major \time 4/4 \sop.1 | \sop.2 | \bar "|." }

alt = { \clef treble \key c \major \time 4/4 \alt.1 | \alt.2 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Soprano" midiInstrument = "choir aahs" } <<
      \new Voice = "sop" \sop
    >>
    \new Lyrics \lyricsto "sop" \sopWords
    \new Staff \with { instrumentName = "Alto" midiInstrument = "choir aahs" } <<
      \new Voice = "alt" \alt
    >>
    \new Lyrics \lyricsto "alt" \sopWords
  >>
  \layout {}
  \midi {}
}
