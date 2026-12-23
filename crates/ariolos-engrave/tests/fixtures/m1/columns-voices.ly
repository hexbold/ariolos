\version "2.26.0"
\language "english"

\header { title = "Two Voices in One Column" tagline = ##f }

% Heads of two voices that start together: shared unisons, unisons that cannot share, seconds, crossed voices, dots and accidentals in both voices.

mel.1 = { << { c''4 c''2 c''4 } \\ { c''4 c''4 c''2 } >> }
mel.2 = { << { d''4 d''2 e''4 } \\ { c''4 c''2 d''4 } >> }
mel.3 = { << { c''4. c''8 c''2 } \\ { c''4. c''8 c''4 c''4 } >> }
mel.4 = { << { a'4. b'8 a'2 } \\ { a'4 a'4 a'2 } >> }
mel.5 = { << { <e'' g''>4 <c'' e''>4 <a' c''>2 } \\ { <c'' e''>4 <a' c''>4 <f' a'>4 <f' b'>4 } >> }
mel.6 = { << { c''4 b'4 c''2 } \\ { e''4 d''4 e''2 } >> }
mel.7 = { << { <g' b'>2. g'4 } \\ { <d' f'>2. e'4 } >> }
mel.8 = { << { g'1 } \\ { g'1 } >> }
mel.9 = { << { fs''4 ef''4 cs''2 } \\ { as'4 c''4 cs''2 } >> }
mel.10 = { << { <d'' e''>2 b'2 } \\ { <a' b'>2 <g' a'>2 } >> }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \mel.9 | \mel.10 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
