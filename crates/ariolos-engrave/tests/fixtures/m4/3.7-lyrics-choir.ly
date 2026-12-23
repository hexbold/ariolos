\version "2.26.0"
\language "english"

\header { title = "Choir Lyrics" tagline = ##f }

% Two staves in a choir, each with its own lyrics line between the staves.

sop.1 = { g'4 a'4 b'4 c''4 }
bas.1 = { g,4 f,4 g,4 a,4 }
sop.2 = { d''2 c''2 }
bas.2 = { b,2 c2 }
sop.3 = { e''4. d''8 c''4 b'4 }
bas.3 = { c4. b,8 a,4 g,4 }
sop.4 = { c''1 }
bas.4 = { c1 }

sop = {
  \clef treble \key c \major \time 4/4
  \sop.1 | \sop.2 | \sop.3 | \sop.4 | \bar "|."
}
bas = {
  \clef bass \key c \major \time 4/4
  \bas.1 | \bas.2 | \bas.3 | \bas.4 | \bar "|."
}

sopWords = \lyricmode {
  Sing we of peace and light, ev -- er -- more re -- joice.
}
basWords = \lyricmode {
  Sing we of peace and light, ev -- er -- more re -- joice.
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
