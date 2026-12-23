\version "2.26.0"
\language "english"

\header { title = "Finger Changes" tagline = ##f }

% Finger changes: on a tied note, on forced sides, stacked with other scripts, on a chord
% member and on a whole chord, on a grace note, on a rest, on neighbouring sixteenths, in a bar
% dense with them; digits on forced sides.

mel.1 = { c''8\finger "4-5" ~ c''8 d''4^\finger "1-2" e''4_\finger "5-4" f''4-3 }
mel.2 = { g''4\finger "4-5"-. a''4-.\finger "2-1"\fermata b'4_3 c''4^2 }
mel.3 = { <c'' e''\finger "3-4" g''-5>2 <g' c'' e''>2\finger "1-2" }
mel.4 = { \grace { d''16\finger "4-5" } c''4 r4\finger "3-1" c''16\finger "4-5" d''16\finger "1-2" e''16\finger "3-4" f''16\finger "2-1" r4 }
mel.5 = { c''8\finger "5-4" e''8\finger "1-2" d''8\finger "4-3" f''8\finger "2-1" e''8\finger "4-5" g''8\finger "2-3" f''8\finger "1-2" a''8\finger "5-4" }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
