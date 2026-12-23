\version "2.26.0"
\language "english"

\header { title = "Swell On A Held Note" tagline = ##f }

% A swell written on short spacers under a held note, between bars of running notes: the
% spacers have no column of their own, so the first hairpin is drawn at its least length and
% ends at the second spacer or past it. The second hairpin starts a small gap after it, on the
% same row. Bars 1, 5, 9, 13: quarter spacers under a whole note; bars 3, 7, 11, 15: under a
% dotted half; bars 4, 8, 12, 16: the swell ended by the next note; bar 17: eighth spacers.

fl.1 = { << { c''1 } \\ { s4\< s4\> s2\! } >> }
fl.2 = { c''8 d''8 e''8 f''8 g''8 a''8 g''8 f''8 }
fl.3 = { << { c''2. } \\ { s4\< s4\> s4\! } >> d''4 }
fl.4 = { << { c''2 } \\ { s4\< s4\> } >> d''2\! }
fl.5 = { << { c''1 } \\ { s4\< s4\> s2\! } >> }
fl.6 = { c''8 d''8 e''8 f''8 g''8 a''8 g''8 f''8 }
fl.7 = { << { c''2. } \\ { s4\< s4\> s4\! } >> d''4 }
fl.8 = { << { c''2 } \\ { s4\< s4\> } >> d''2\! }
fl.9 = { << { c''1 } \\ { s4\< s4\> s2\! } >> }
fl.10 = { c''8 d''8 e''8 f''8 g''8 a''8 g''8 f''8 }
fl.11 = { << { c''2. } \\ { s4\< s4\> s4\! } >> d''4 }
fl.12 = { << { c''2 } \\ { s4\< s4\> } >> d''2\! }
fl.13 = { << { c''1 } \\ { s4\< s4\> s2\! } >> }
fl.14 = { c''8 d''8 e''8 f''8 g''8 a''8 g''8 f''8 }
fl.15 = { << { c''2. } \\ { s4\< s4\> s4\! } >> d''4 }
fl.16 = { << { c''2 } \\ { s4\< s4\> } >> d''2\! }
fl.17 = { << { c''1 } \\ { s8\< s8\> s2.\! } >> }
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
