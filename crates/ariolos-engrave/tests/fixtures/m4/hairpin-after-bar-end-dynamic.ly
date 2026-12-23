\version "2.26.0"
\language "english"

\header { title = "Hairpin After A Dynamic At The Bar's End" tagline = ##f }

% A dynamic on a short spacer at a bar's end, under a held note, has no column; a hairpin from
% the next bar's first moment (on a spacer, bars 2 and 5, or on the note, bar 8) starts at that
% bar's note. The bar keeps the room between them, also on narrow lines, so dynamic, hairpin
% and end dynamic stand in one row (tests/rows.rs; a hairpin in the bar of its dynamic:
% hairpin-after-spacer-dynamic.ly).

fl.1 = { << { c''1 } \\ { s2. s4\mf } >> }
fl.2 = { << { c''1 } \\ { s4\> s2. } >> }
fl.3 = { c''1\p }
fl.4 = { << { c''1 } \\ { s2. s8\mf s8 } >> }
fl.5 = { << { c''1 } \\ { s8\> s8 s2. } >> }
fl.6 = { c''1\p }
fl.7 = { << { c''1 } \\ { s2. s4\mf } >> }
fl.8 = { c''1\> }
fl.9 = { c''1\p }

flute = {
  \clef treble \key c \major \time 4/4
  \fl.1 | \fl.2 | \fl.3 | \fl.4 | \fl.5 | \fl.6 | \fl.7 | \fl.8 | \fl.9 | \bar "|."
}

\score {
  \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \flute
  \layout {}
  \midi {}
}
