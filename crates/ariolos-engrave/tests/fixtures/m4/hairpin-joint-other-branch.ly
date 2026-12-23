\version "2.26.0"
\language "english"

\header { title = "Hairpins On Spacers Beside Another Branch's Dynamics" tagline = ##f }

% Hairpins written on spacers of one `<< \\ >>` branch where the other branch's notes carry
% the dynamics, in both branch orders (notation-recheck-4-1). Each hairpin starts after the
% dynamic at its spacer's column and ends before the next, on their row; the bar gives it its
% least length and gaps between them. Bars 1 to 4: joints a quarter apart (`\< f \>` and
% `\> pp \<`). Bars 6, 9, 12 and 15: half and dotted-half notes between bars of sixteenths,
% which squeeze the line at larger staff sizes; the second hairpin ends at the next bar's
% dynamic.

fl.1 = { << { c''4\p d''4\f e''2\p } \\ { s4\< s4\> s2\! } >> }
fl.2 = { << { s4\< s4\> s2\! } \\ { c''4\p d''4\f e''2\p } >> }
fl.3 = { << { c''4\mf d''4\pp e''2\f } \\ { s4\> s4\< s2\! } >> }
fl.4 = { << { s4\> s4\< s2\! } \\ { c''4\mf d''4\pp e''2\f } >> }
fl.5 = { c''16 d''16 e''16 f''16 g''16 a''16 g''16 f''16 e''16 d''16 c''16 d''16 e''16 f''16 g''16 a''16 }
fl.6 = { << { c''2\p d''2\f } \\ { s2\< s2\> } >> }
fl.7 = { e''16\p d''16 c''16 d''16 e''16 f''16 g''16 a''16 g''16 f''16 e''16 d''16 c''16 d''16 e''16 f''16 }
fl.8 = { c''16 d''16 e''16 f''16 g''16 a''16 g''16 f''16 e''16 d''16 c''16 d''16 e''16 f''16 g''16 a''16 }
fl.9 = { << { s2\< s2\> } \\ { c''2\p d''2\f } >> }
fl.10 = { e''16\p d''16 c''16 d''16 e''16 f''16 g''16 a''16 g''16 f''16 e''16 d''16 c''16 d''16 e''16 f''16 }
fl.11 = { c''16 d''16 e''16 f''16 g''16 a''16 g''16 f''16 e''16 d''16 c''16 d''16 e''16 f''16 g''16 a''16 }
fl.12 = { << { c''2.\mf d''4\ff } \\ { s4\> s2 s4\< } >> }
fl.13 = { e''16\fff d''16 c''16 d''16 e''16 f''16 g''16 a''16 g''16 f''16 e''16 d''16 c''16 d''16 e''16 f''16 }
fl.14 = { c''16 d''16 e''16 f''16 g''16 a''16 g''16 f''16 e''16 d''16 c''16 d''16 e''16 f''16 g''16 a''16 }
fl.15 = { << { s4\< s2 s4\> } \\ { c''2.\p d''4\f } >> }
fl.16 = { e''1\pp }

flute = {
  \clef treble \key c \major \time 4/4
  \fl.1 | \fl.2 | \fl.3 | \fl.4 | \fl.5 | \fl.6 | \fl.7 | \fl.8 | \fl.9 | \fl.10 | \fl.11 | \fl.12 | \fl.13 | \fl.14 | \fl.15 | \fl.16 | \bar "|."
}

\score {
  \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \flute
  \layout {}
  \midi {}
}
