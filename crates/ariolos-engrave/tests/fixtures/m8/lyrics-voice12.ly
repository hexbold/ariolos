\version "2.26.0"
\language "english"

\header { title = "Both voices" tagline = ##f }

% Two voices on one staff, each with a verse: the upper voice's verse first, then the lower one's.
sop.1 = { e''2 d''2 }
alt.1 = { c''4 b'8 a'8 g'2 }
sop.2 = { c''1 }
alt.2 = { g'4 a'4 g'2 }

sopWords = \lyricmode { High a -- bove }
altWords = \lyricmode { Sing a -- gain the song so sweet }

sop = {
  \voiceOne \clef treble \key c \major \time 4/4
  \sop.1 | \sop.2 | \bar "|."
}
alt = {
  \voiceTwo \clef treble \key c \major \time 4/4
  \alt.1 | \alt.2 | \bar "|."
}

\score {
  <<
    \new Staff \with { midiInstrument = "choir aahs" } << \new Voice = "sop" \sop \new Voice = "alt" \alt >>
    \new Lyrics \lyricsto "sop" \sopWords
    \new Lyrics \lyricsto "alt" \altWords
  >>
  \layout {}
  \midi {}
}
