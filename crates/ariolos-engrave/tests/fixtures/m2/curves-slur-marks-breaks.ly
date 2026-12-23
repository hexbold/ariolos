\version "2.26.0"
\language "english"

\header { title = "Marks at Slur Ends across Line Breaks" tagline = ##f }

% Every bar line carries a slur over a leap of a tenth with an accent on the note beside the
% bar line: odd bars end with the accented note that starts the slur, even bars end with the
% high note whose slur ends on the next bar's accented note. Wherever a line breaks, an accent
% stands at the line's end or at the next line's start, and its slur piece leaves it steeply.
% The accent keeps its place at the note, the slur's end stands beyond it. Upper staff: stems
% down, slur and accents above. Lower staff: stems up, slur and accents below.

upper.1 = { c''2. c''4->( }
lower.1 = { c2. c4->( }

upper.2 = { ef'''4) c''2 ef'''4( }
lower.2 = { af,,4) c2 af,,4( }

upper.3 = { c''4->) c''2 c''4->( }
lower.3 = { c4->) c2 c4->( }

upper.4 = { ef'''4) c''2 ef'''4( }
lower.4 = { af,,4) c2 af,,4( }

upper.5 = { c''4->) c''2 c''4->( }
lower.5 = { c4->) c2 c4->( }

upper.6 = { ef'''4) c''2 ef'''4( }
lower.6 = { af,,4) c2 af,,4( }

upper.7 = { c''4->) c''2 c''4->( }
lower.7 = { c4->) c2 c4->( }

upper.8 = { ef'''4) c''2 ef'''4( }
lower.8 = { af,,4) c2 af,,4( }

upper.9 = { c''4->) c''2 c''4->( }
lower.9 = { c4->) c2 c4->( }

upper.10 = { ef'''4) c''2 ef'''4( }
lower.10 = { af,,4) c2 af,,4( }

upper.11 = { c''4->) c''2 c''4->( }
lower.11 = { c4->) c2 c4->( }

upper.12 = { ef'''4) c''2 ef'''4( }
lower.12 = { af,,4) c2 af,,4( }

upper.13 = { c''4->) c''2 c''4->( }
lower.13 = { c4->) c2 c4->( }

upper.14 = { ef'''4) c''2 ef'''4( }
lower.14 = { af,,4) c2 af,,4( }

upper.15 = { c''4->) c''2 c''4->( }
lower.15 = { c4->) c2 c4->( }

upper.16 = { ef'''4) c''2 ef'''4( }
lower.16 = { af,,4) c2 af,,4( }

upper.17 = { c''4->) c''2. }
lower.17 = { c4->) c2. }

upperPart = {
  \clef treble \key c \major \time 4/4
  \upper.1 | \upper.2 | \upper.3 | \upper.4 | \upper.5 | \upper.6 | \upper.7 | \upper.8 |
  \upper.9 | \upper.10 | \upper.11 | \upper.12 | \upper.13 | \upper.14 | \upper.15 |
  \upper.16 | \upper.17 | \bar "|."
}

lowerPart = {
  \clef bass \key c \major \time 4/4
  \lower.1 | \lower.2 | \lower.3 | \lower.4 | \lower.5 | \lower.6 | \lower.7 | \lower.8 |
  \lower.9 | \lower.10 | \lower.11 | \lower.12 | \lower.13 | \lower.14 | \lower.15 |
  \lower.16 | \lower.17 | \bar "|."
}

\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff = "upper" \upperPart
    \new Staff = "lower" \lowerPart
  >>
  \layout {}
  \midi {}
}
