\version "2.26.0"
\language "english"

\header { title = "Beams in Every Meter" tagline = ##f }

% Eighths in fourteen meters, a time change at each bar line; automatic beam groups follow the meter.

mel.1 = { g'8 b'8 d''8 g'8 }
mel.2 = { g'8 b'8 d''8 g'8 b'8 d''8 }
mel.3 = { g'8 b'8 d''8 g'8 b'8 d''8 g'8 b'8 }
mel.4 = { g'8 b'8 d''8 g'8 b'8 d''8 g'8 b'8 }
mel.5 = { g'8 b'8 d''8 }
mel.6 = { g'8 b'8 d''8 g'8 b'8 d''8 }
mel.7 = { g'8 b'8 d''8 g'8 b'8 d''8 g'8 b'8 d''8 }
mel.8 = { g'8 b'8 d''8 g'8 b'8 d''8 g'8 b'8 d''8 g'8 b'8 d''8 }
mel.9 = { g'8 b'8 d''8 g'8 b'8 }
mel.10 = { g'8 b'8 d''8 g'8 b'8 d''8 g'8 }
mel.11 = { g'8 b'8 d''8 g'8 b'8 d''8 g'8 b'8 d''8 g'8 }
mel.12 = { g'8 b'8 d''8 g'8 b'8 d''8 g'8 b'8 d''8 g'8 b'8 d''8 g'8 b'8 }
mel.13 = { g'8 b'8 d''8 g'8 b'8 d''8 g'8 b'8 d''8 g'8 b'8 d''8 }
mel.14 = { g'8 b'8 d''8 g'8 b'8 d''8 g'8 b'8 d''8 g'8 b'8 d''8 }

mel = {
  \clef treble \key c \major \time 2/4
  \mel.1 | \time 3/4 \mel.2 | \time 4/4 \mel.3 | \time 2/2 \mel.4 | \time 3/8 \mel.5 |
  \time 6/8 \mel.6 | \time 9/8 \mel.7 | \time 12/8 \mel.8 | \time 5/8 \mel.9 |
  \time 7/8 \mel.10 | \time 5/4 \mel.11 | \time 7/4 \mel.12 | \time 6/4 \mel.13 |
  \time 3/2 \mel.14 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
