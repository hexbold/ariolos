\version "2.26.0"
\language "english"

\header { title = "Swell On A Held Note, Its Ends" tagline = ##f }

% A swell written on short spacers under a held note, at the ends of the room it has: the
% spacing gives the two hairpins their least length, so they keep their row and their bar.
% Bars 1 and 10: ended by a dynamic on a spacer, which stays on the row. Bars 3 and 12: the
% same with the next note close. Bars 4 and 13: eighth spacers at the bar's end, ended by the
% next bar's dynamic. Bars 6 and 15: the same after a half note, ended by the next bar's swell
% (bars 7 and 16), which keeps its own beats. Bars 8 and 17: sixteenth spacers ended by `\!` on
% the bar's last spacer. Several page widths put line breaks after these bars.

fl.1 = { << { c''1 } \\ { s4\< s4\> s2\p } >> }
fl.2 = { c''8 d''8 e''8 f''8 g''8 a''8 g''8 f''8 }
fl.3 = { << { c''2. } \\ { s4\< s4\> s4\mp } >> d''4 }
fl.4 = { << { c''1 } \\ { s2. s8\< s8\> } >> }
fl.5 = { c''1\p }
fl.6 = { << { c''2 c''2~ } \\ { s2 s4 s8\< s8\> } >> }
fl.7 = { << { c''1 } \\ { s4\< s4\> s2\! } >> }
fl.8 = { << { c''1 } \\ { s2. s16\< s16\> s8\! } >> }
fl.9 = { c''8 d''8 e''8 f''8 g''8 a''8 g''8 f''8 }
fl.10 = { << { c''1 } \\ { s4\< s4\> s2\p } >> }
fl.11 = { c''8 d''8 e''8 f''8 g''8 a''8 g''8 f''8 }
fl.12 = { << { c''2. } \\ { s4\< s4\> s4\mp } >> d''4 }
fl.13 = { << { c''1 } \\ { s2. s8\< s8\> } >> }
fl.14 = { c''1\p }
fl.15 = { << { c''2 c''2~ } \\ { s2 s4 s8\< s8\> } >> }
fl.16 = { << { c''1 } \\ { s4\< s4\> s2\! } >> }
fl.17 = { << { c''1 } \\ { s2. s16\< s16\> s8\! } >> }
fl.18 = { c''1 }

flute = {
  \clef treble \key c \major \time 4/4
  \fl.1 | \fl.2 | \fl.3 | \fl.4 | \fl.5 | \fl.6 | \fl.7 | \fl.8 | \fl.9 | \fl.10 | \fl.11 | \fl.12 | \fl.13 | \fl.14 | \fl.15 | \fl.16 | \fl.17 | \fl.18 | \bar "|."
}

\score {
  \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \flute
  \layout {}
  \midi {}
}
