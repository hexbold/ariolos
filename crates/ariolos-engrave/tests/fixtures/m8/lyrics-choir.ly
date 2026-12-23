\version "2.26.0"
\language "english"

\header { title = "Choir" tagline = ##f }

% A choir staff of two sung staves, each with its own verse under it.
sop.1 = { g'4 a'4 b'4 c''4 }
bas.1 = { g,4 f,4 g,4 a,4 }
sop.2 = { d''2 c''2 }
bas.2 = { b,2 c2 }

sopWords = \lyricmode { Sing we of peace and light }
basWords = \lyricmode { Ev -- er -- more re -- joice now }

sop = {
  \clef treble \key c \major \time 4/4
  \sop.1 | \sop.2 | \bar "|."
}
bas = {
  \clef bass \key c \major \time 4/4
  \bas.1 | \bas.2 | \bar "|."
}

\score {
  \new ChoirStaff <<
    \new Staff \with { instrumentName = "Soprano" shortInstrumentName = "S." midiInstrument = "choir aahs" } << \new Voice = "sop" \sop >>
    \new Lyrics \lyricsto "sop" \sopWords
    \new Staff \with { instrumentName = "Bass" shortInstrumentName = "B." midiInstrument = "choir aahs" } << \new Voice = "bas" \bas >>
    \new Lyrics \lyricsto "bas" \basWords
  >>
  \layout {}
  \midi {}
}
