\version "2.26.0"
\language "english"

\header {
  title = "Two Voices"
  tagline = ##f
}

sop.1 = { c''4 d''4 e''2 }
alt.1 = { a'4 b'4 c''2 }

words = \lyricmode { Sing a long now }

sop = { \clef treble \key c \major \time 4/4 \sop.1 | \bar "|." }

alt = { \clef treble \key c \major \time 4/4 \alt.1 | \bar "|." }

% `\addlyrics` after a staff of two voices: LilyPond aligns the words to a voice of its own
% choosing.
\score {
  \new Staff \with { midiInstrument = "choir aahs" } << \new Voice = "sop" { \voiceOne \sop } \new Voice = "alt" { \voiceTwo \alt } >>
  \addlyrics \words
  \layout {}
  \midi {}
}
