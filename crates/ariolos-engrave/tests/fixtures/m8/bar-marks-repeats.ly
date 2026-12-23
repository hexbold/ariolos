\version "2.26.0"
\language "english"

\header { title = "bar marks repeats" tagline = ##f }

% Bar marks around a volta repeat: a segno and a text at its start, a jump at the end of the
% first ending, a text at the start of the second, \fine at its end (the repeat sign stays a
% final bar line there), a jump at the end of the piece.

mel.1 = { c''4 d''4 e''4 f''4 }
mel.2 = { g''2 e''2 }
mel.3 = { d''4 c''4 b'4 a'4 }
mel.4 = { g'1 }
mel.5 = { b'2 d''2 }
mel.6 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \repeat volta 2 { \segnoMark \default \textMark "dolce" \mel.2 | \mel.3 | }
  \alternative { { \mel.4 | \jump "D.S." } { \textMark "Solo" \mel.5 | \fine } }
  \mel.6 | \jump "D.C. al Fine" \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
