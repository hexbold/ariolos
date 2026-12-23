\version "2.26.0"
\language "english"

\header { title = "Hairpin After A Dynamic Under A Held Note" tagline = ##f }

% A dynamic, then a hairpin starting on a later short spacer under a held note. The hairpin
% starts after the dynamic, so the two and the dynamic ending it keep one row; the bar gives
% that room. Bars 1, 3, 5, 6: the dynamic on the spacer of the bar's first moment. Bars 7 and
% 9: on a spacer between columns itself. Bars 11 and 13: on the held note in the other branch.
% Bar 15: the hairpin starts at the held note's moment, beside its dynamic. Bars 17 and 18:
% bars 15 and 13 (at mid-bar) with the spacer branch written first. Bars 20 to 25: a hairpin
% ends at the dynamic of the other branch and the next starts there (`\< f \>`), in both
% branch orders. Bars 27 and 28: from one such dynamic to the next, where a low note takes the
% second one's row lower: the hairpins follow it. Several page widths put line breaks after
% these bars.

fl.1 = { << { c''1 } \\ { s4\p s4\< s2 } >> }
fl.2 = { c''1\f }
fl.3 = { << { c''1 } \\ { s4\pp s4\< s4 s4\! } >> }
fl.4 = { c''8 d''8 e''8 f''8 g''8 a''8 g''8 f''8 }
fl.5 = { << { c''2. } \\ { s4\mf s4\> s4\p } >> d''4 }
fl.6 = { << { c''1 } \\ { s8\sfz s8\> s4 s2\pp } >> }
fl.7 = { << { c''1 } \\ { s2 s4\mp s4\< } >> }
fl.8 = { c''1\f }
fl.9 = { << { c''1 } \\ { s2 s8\mp s8\< s4 } >> }
fl.10 = { c''1\f }
fl.11 = { << { c''1\p } \\ { s4 s4\< s2 } >> }
fl.12 = { c''1\f }
fl.13 = { << { c''1\mf } \\ { s2 s2\> } >> }
fl.14 = { c''1\p }
fl.15 = { << { c''1\p } \\ { s4\< s4\> s2\pp } >> }
fl.16 = { c''1 }
fl.17 = { << { s4\< s4\> s2\pp } \\ { c''1\p } >> }
fl.18 = { << { s2 s2\> } \\ { c''2 d''2\mf } >> }
fl.19 = { c''1\p }
fl.20 = { << { c''1 } \\ { s1\< } >> }
fl.21 = { << { c''1\f } \\ { s2\> s2 } >> }
fl.22 = { << { s2\> s2 } \\ { c''1\f } >> }
fl.23 = { c''1\p }
fl.24 = { << { s1\< } \\ { c''1 } >> }
fl.25 = { << { s2\> s2 } \\ { c''1\ff } >> }
fl.26 = { c''1\p }
fl.27 = { << { c''1\p } \\ { s2\< s2 } >> }
fl.28 = { << { s2\> s2 } \\ { c'1\f } >> }
fl.29 = { c''1\p }

flute = {
  \clef treble \key c \major \time 4/4
  \fl.1 | \fl.2 | \fl.3 | \fl.4 | \fl.5 | \fl.6 | \fl.7 | \fl.8 | \fl.9 | \fl.10 | \fl.11 | \fl.12 | \fl.13 | \fl.14 | \fl.15 | \fl.16 |
  \fl.17 | \fl.18 | \fl.19 | \fl.20 | \fl.21 | \fl.22 | \fl.23 | \fl.24 | \fl.25 | \fl.26 | \fl.27 | \fl.28 | \fl.29 | \bar "|."
}

\score {
  \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \flute
  \layout {}
  \midi {}
}
