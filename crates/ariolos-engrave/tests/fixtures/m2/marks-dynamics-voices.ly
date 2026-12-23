\version "2.26.0"
\language "english"

\header { title = "Dynamics of Two Voices" tagline = ##f }

% Two voices of one stream (<< \\ >>), dynamics below the staff: equal dynamics at one moment are drawn
% once, at different moments both (bars 1 and 9), a voice's hairpin ends at its own next dynamic, a
% stream's crescendo ends in a branch (bar 10 to 11) and a branch's after the >> (bar 4 to 5).

dv.1 = { << { r2 c''4\mf r4 } \\ { R1\mf } >> }
dv.2 = { << { r2. r8 fs'8\f } \\ { r2. r8 e'8\f } >> }
dv.3 = { << { <e' a'>2~\sfz <e' a'>2 } \\ { <e' a'>2\sfz r2 } >> }
dv.4 = { << { d''4\p\< e''4 f''4 g''4 } \\ { c''4\p\< d''4 e''4 f''4 } >> }
dv.5 = { a''1\f }
dv.6 = { << { c''2\< d''2 } \\ { a'4 b'4\< c''2 } >> }
dv.7 = { << { e''1\f } \\ { c''1\f } >> }
dv.8 = { << { d''2\f\> c''2\p } \\ { c''2\p\< d''2\f } >> }
dv.9 = { << { \grace { c''16\p d''16 } e''2 r2 } \\ { \grace { a'16 b'16\p } c''2 r2 } >> }
dv.10 = { c''1\< }
dv.11 = { << { d''1\f } \\ { b'1 } >> }

dvPart = { \clef treble \key c \major \time 4/4 \dv.1 | \dv.2 | \dv.3 | \dv.4 | \dv.5 | \dv.6 | \dv.7 | \dv.8 | \dv.9 | \dv.10 | \dv.11 | \bar "|." }
\score {
  \new Staff \with { instrumentName = "Flutes" } \dvPart
  \layout {}
  \midi {}
}
