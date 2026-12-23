\version "2.26.0"
\language "english"

\header { title = "Slurs Starting at Ties" tagline = ##f }

% A tie into the note a slur starts on, tie and slur on the same side: stems down with both
% above (cello, heads in spaces and on lines), stems up with both below (violin). The slur's
% start keeps 0.5 sp from the tie's end.
% Bars 9 to 12: the slur ends on the note a tie ends on (the tie lies inside the slur).
% Bars 13 to 16: the slur ends on the note a tie starts from.
% Bars 17 to 20: the slur starts on a note that one tie enters and another leaves.
% Bars 21 to 22: the slur ends on such a note.

vc.1 = { e2.~ }
vc.2 = { e4( d4 c4) }
vc.3 = { g2.~ }
vc.4 = { g4( f4 e4) }
vc.5 = { f2.~ }
vc.6 = { f4( e4 d4) }
vc.7 = { a2.~ }
vc.8 = { a4( g4 f4) }
vc.9 = { e4( f4 g4~ }
vc.10 = { g2.) }
vc.11 = { a4( g4 f4~ }
vc.12 = { f2.) }
vc.13 = { e4( f4 g4)~ }
vc.14 = { g2. }
vc.15 = { a4( g4 f4)~ }
vc.16 = { f2. }
vc.17 = { g2~ g4~( }
vc.18 = { g4 f4 e4) }
vc.19 = { a,2~ a,4~( }
vc.20 = { a,4 b,4 c4) }
vc.21 = { c4( b,4 a,4~ }
vc.22 = { a,4)~ a,4 r4 }

vn.1 = { e'2.~ }
vn.2 = { e'4( f'4 g'4) }
vn.3 = { g'2.~ }
vn.4 = { g'4( a'4 f'4) }
vn.5 = { f'2.~ }
vn.6 = { f'4( g'4 a'4) }
vn.7 = { a'2.~ }
vn.8 = { a'4( g'4 f'4) }
vn.9 = { e'4( f'4 g'4~ }
vn.10 = { g'2.) }
vn.11 = { a'4( g'4 f'4~ }
vn.12 = { f'2.) }
vn.13 = { e'4( f'4 g'4)~ }
vn.14 = { g'2. }
vn.15 = { a'4( g'4 f'4)~ }
vn.16 = { f'2. }
vn.17 = { g'2~ g'4~( }
vn.18 = { g'4 a'4 f'4) }
vn.19 = { c''2~ c''4~( }
vn.20 = { c''4 b'4 a'4) }
vn.21 = { d''4( c''4 b'4~ }
vn.22 = { b'4)~ b'4 r4 }

vn = {
  \clef treble \key c \major \time 3/4
  \vn.1 | \vn.2 | \vn.3 | \vn.4 | \vn.5 | \vn.6 | \vn.7 | \vn.8 | \vn.9 | \vn.10 | \vn.11 | \vn.12 |
  \vn.13 | \vn.14 | \vn.15 | \vn.16 | \vn.17 | \vn.18 | \vn.19 | \vn.20 | \vn.21 | \vn.22 | \bar "|."
}

vc = {
  \clef bass \key c \major \time 3/4
  \vc.1 | \vc.2 | \vc.3 | \vc.4 | \vc.5 | \vc.6 | \vc.7 | \vc.8 | \vc.9 | \vc.10 | \vc.11 | \vc.12 |
  \vc.13 | \vc.14 | \vc.15 | \vc.16 | \vc.17 | \vc.18 | \vc.19 | \vc.20 | \vc.21 | \vc.22 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Violin" midiInstrument = "violin" } \vn
    \new Staff \with { instrumentName = "Violoncello" midiInstrument = "cello" } \vc
  >>
  \layout {}
  \midi {}
}
