\version "2.26.0"
\language "english"

\header { title = "Slurs and Ties across Line Breaks" tagline = ##f }

% Every bar line carries a note that a slur and a tie leave on the same side, so wherever a
% line breaks, both are broken there together. Their open ends stand at the line's end and at
% the next line's start, the slur's outside the tie's, apart. Upper staff: slur and tie above,
% the slur running on to a stem-up note. Lower staff: stems up, slur and tie below, the note
% at the bar line tied on both sides.

upper.1 = { e''2 d''4 c''4~( }
lower.1 = { c2 b,4 c4~( }

upper.2 = { c''4 b'4 a'4) c''4~( }
lower.2 = { c4 a,2)~ a,4~( }

upper.3 = { c''4 b'4 a'4) c''4~( }
lower.3 = { a,4 c2)~ c4~( }

upper.4 = { c''4 b'4 a'4) c''4~( }
lower.4 = { c4 a,2)~ a,4~( }

upper.5 = { c''4 b'4 a'4) c''4~( }
lower.5 = { a,4 c2)~ c4~( }

upper.6 = { c''4 b'4 a'4) c''4~( }
lower.6 = { c4 a,2)~ a,4~( }

upper.7 = { c''4 b'4 a'4) c''4~( }
lower.7 = { a,4 c2)~ c4~( }

upper.8 = { c''4 b'4 a'4) c''4~( }
lower.8 = { c4 a,2)~ a,4~( }

upper.9 = { c''4 b'4 a'4) c''4~( }
lower.9 = { a,4 c2)~ c4~( }

upper.10 = { c''4 b'4 a'4) c''4~( }
lower.10 = { c4 a,2)~ a,4~( }

upper.11 = { c''4 b'4 a'4) c''4~( }
lower.11 = { a,4 c2)~ c4~( }

upper.12 = { c''4 b'4 a'4) c''4~( }
lower.12 = { c4 a,2)~ a,4~( }

upper.13 = { c''4 b'4 a'4) c''4~( }
lower.13 = { a,4 c2)~ c4~( }

upper.14 = { c''4 b'4 a'4) c''4~( }
lower.14 = { c4 a,2)~ a,4~( }

upper.15 = { c''4 b'4 a'4) c''4~( }
lower.15 = { a,4 c2)~ c4~( }

upper.16 = { c''4 b'4 a'4) c''4~( }
lower.16 = { c4 a,2)~ a,4~( }

upper.17 = { c''4 b'4 a'4) c''4~( }
lower.17 = { a,4 c2)~ c4~( }

upper.18 = { c''4 b'4 a'4) c''4~( }
lower.18 = { c4 a,2)~ a,4~( }

upper.19 = { c''4 b'4 a'4) c''4~( }
lower.19 = { a,4 c2)~ c4~( }

upper.20 = { c''4 b'4 a'2) }
lower.20 = { c4 a,2.) }

upperPart = {
  \clef treble \key c \major \time 4/4
  \upper.1 | \upper.2 | \upper.3 | \upper.4 | \upper.5 | \upper.6 | \upper.7 | \upper.8 |
  \upper.9 | \upper.10 | \upper.11 | \upper.12 | \upper.13 | \upper.14 | \upper.15 | \upper.16 |
  \upper.17 | \upper.18 | \upper.19 | \upper.20 | \bar "|."
}

lowerPart = {
  \clef bass \key c \major \time 4/4
  \lower.1 | \lower.2 | \lower.3 | \lower.4 | \lower.5 | \lower.6 | \lower.7 | \lower.8 |
  \lower.9 | \lower.10 | \lower.11 | \lower.12 | \lower.13 | \lower.14 | \lower.15 | \lower.16 |
  \lower.17 | \lower.18 | \lower.19 | \lower.20 | \bar "|."
}

\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff = "upper" \upperPart
    \new Staff = "lower" \lowerPart
  >>
  \layout {}
  \midi {}
}
