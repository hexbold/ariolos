\version "2.26.0"
\language "english"

\header { title = "The Title Page Keeps Two Systems" composer = "Composer" tagline = ##f }

% Three systems of eight staves under a title. Each fills a little more than half of page 1
% (under its title) and a little less than half of a later page. Page 1 holds two of them and
% the last page one (2 | 1, as LilyPond sets them), not page 1 one with its staves spread and
% the last page two.

sta.1 = { c''4\f e''4 g'4 c''4 }
stb.1 = { c''4\f e''4 g'4 c''4 }
stc.1 = { c''4\f e''4 g'4 c''4 }
std.1 = { c''4\f e''4 g'4 c''4 }
ste.1 = { c''4\f e''4 g'4 c''4 }
stf.1 = { c''4\f e''4 g'4 c''4 }
stg.1 = { c4\f e4 g4 c4 }
sth.1 = { c4\f e4 g4 c4 }

sta.2 = { c''4 e''4 g'4 c''4 }
stb.2 = { c''4 e''4 g'4 c''4 }
stc.2 = { c''4 e''4 g'4 c''4 }
std.2 = { c''4 e''4 g'4 c''4 }
ste.2 = { c''4 e''4 g'4 c''4 }
stf.2 = { c''4 e''4 g'4 c''4 }
stg.2 = { c4 e4 g4 c4 }
sth.2 = { c4 e4 g4 c4 }

sta.3 = { c''4 e''4 g'4 c''4 }
stb.3 = { c''4 e''4 g'4 c''4 }
stc.3 = { c''4 e''4 g'4 c''4 }
std.3 = { c''4 e''4 g'4 c''4 }
ste.3 = { c''4 e''4 g'4 c''4 }
stf.3 = { c''4 e''4 g'4 c''4 }
stg.3 = { c4 e4 g4 c4 }
sth.3 = { c4 e4 g4 c4 }

sta.4 = { c''4 e''4 g'4 c''4 }
stb.4 = { c''4 e''4 g'4 c''4 }
stc.4 = { c''4 e''4 g'4 c''4 }
std.4 = { c''4 e''4 g'4 c''4 }
ste.4 = { c''4 e''4 g'4 c''4 }
stf.4 = { c''4 e''4 g'4 c''4 }
stg.4 = { c4 e4 g4 c4 }
sth.4 = { c4 e4 g4 c4 }

sta.5 = { c''4 e''4 g'4 c''4 }
stb.5 = { c''4 e''4 g'4 c''4 }
stc.5 = { c''4 e''4 g'4 c''4 }
std.5 = { c''4 e''4 g'4 c''4 }
ste.5 = { c''4 e''4 g'4 c''4 }
stf.5 = { c''4 e''4 g'4 c''4 }
stg.5 = { c4 e4 g4 c4 }
sth.5 = { c4 e4 g4 c4 }

sta.6 = { c''4 e''4 g'4 c''4 }
stb.6 = { c''4 e''4 g'4 c''4 }
stc.6 = { c''4 e''4 g'4 c''4 }
std.6 = { c''4 e''4 g'4 c''4 }
ste.6 = { c''4 e''4 g'4 c''4 }
stf.6 = { c''4 e''4 g'4 c''4 }
stg.6 = { c4 e4 g4 c4 }
sth.6 = { c4 e4 g4 c4 }

sta.7 = { c''4 e''4 g'4 c''4 }
stb.7 = { c''4 e''4 g'4 c''4 }
stc.7 = { c''4 e''4 g'4 c''4 }
std.7 = { c''4 e''4 g'4 c''4 }
ste.7 = { c''4 e''4 g'4 c''4 }
stf.7 = { c''4 e''4 g'4 c''4 }
stg.7 = { c4 e4 g4 c4 }
sth.7 = { c4 e4 g4 c4 }

sta.8 = { c''4 e''4 g'4 c''4 }
stb.8 = { c''4 e''4 g'4 c''4 }
stc.8 = { c''4 e''4 g'4 c''4 }
std.8 = { c''4 e''4 g'4 c''4 }
ste.8 = { c''4 e''4 g'4 c''4 }
stf.8 = { c''4 e''4 g'4 c''4 }
stg.8 = { c4 e4 g4 c4 }
sth.8 = { c4 e4 g4 c4 }

sta.9 = { c''4 e''4 g'4 c''4 }
stb.9 = { c''4 e''4 g'4 c''4 }
stc.9 = { c''4 e''4 g'4 c''4 }
std.9 = { c''4 e''4 g'4 c''4 }
ste.9 = { c''4 e''4 g'4 c''4 }
stf.9 = { c''4 e''4 g'4 c''4 }
stg.9 = { c4 e4 g4 c4 }
sth.9 = { c4 e4 g4 c4 }

sta.10 = { c''4 e''4 g'4 c''4 }
stb.10 = { c''4 e''4 g'4 c''4 }
stc.10 = { c''4 e''4 g'4 c''4 }
std.10 = { c''4 e''4 g'4 c''4 }
ste.10 = { c''4 e''4 g'4 c''4 }
stf.10 = { c''4 e''4 g'4 c''4 }
stg.10 = { c4 e4 g4 c4 }
sth.10 = { c4 e4 g4 c4 }

sta.11 = { c''4 e''4 g'4 c''4 }
stb.11 = { c''4 e''4 g'4 c''4 }
stc.11 = { c''4 e''4 g'4 c''4 }
std.11 = { c''4 e''4 g'4 c''4 }
ste.11 = { c''4 e''4 g'4 c''4 }
stf.11 = { c''4 e''4 g'4 c''4 }
stg.11 = { c4 e4 g4 c4 }
sth.11 = { c4 e4 g4 c4 }

sta.12 = { c''4 e''4 g'4 c''4 }
stb.12 = { c''4 e''4 g'4 c''4 }
stc.12 = { c''4 e''4 g'4 c''4 }
std.12 = { c''4 e''4 g'4 c''4 }
ste.12 = { c''4 e''4 g'4 c''4 }
stf.12 = { c''4 e''4 g'4 c''4 }
stg.12 = { c4 e4 g4 c4 }
sth.12 = { c4 e4 g4 c4 }

sta.13 = { c''4 e''4 g'4 c''4 }
stb.13 = { c''4 e''4 g'4 c''4 }
stc.13 = { c''4 e''4 g'4 c''4 }
std.13 = { c''4 e''4 g'4 c''4 }
ste.13 = { c''4 e''4 g'4 c''4 }
stf.13 = { c''4 e''4 g'4 c''4 }
stg.13 = { c4 e4 g4 c4 }
sth.13 = { c4 e4 g4 c4 }

sta.14 = { c''4 e''4 g'4 c''4 }
stb.14 = { c''4 e''4 g'4 c''4 }
stc.14 = { c''4 e''4 g'4 c''4 }
std.14 = { c''4 e''4 g'4 c''4 }
ste.14 = { c''4 e''4 g'4 c''4 }
stf.14 = { c''4 e''4 g'4 c''4 }
stg.14 = { c4 e4 g4 c4 }
sth.14 = { c4 e4 g4 c4 }

sta.15 = { c''4 e''4 g'4 c''4 }
stb.15 = { c''4 e''4 g'4 c''4 }
stc.15 = { c''4 e''4 g'4 c''4 }
std.15 = { c''4 e''4 g'4 c''4 }
ste.15 = { c''4 e''4 g'4 c''4 }
stf.15 = { c''4 e''4 g'4 c''4 }
stg.15 = { c4 e4 g4 c4 }
sth.15 = { c4 e4 g4 c4 }

sta.16 = { c''4 e''4 g'4 c''4 }
stb.16 = { c''4 e''4 g'4 c''4 }
stc.16 = { c''4 e''4 g'4 c''4 }
std.16 = { c''4 e''4 g'4 c''4 }
ste.16 = { c''4 e''4 g'4 c''4 }
stf.16 = { c''4 e''4 g'4 c''4 }
stg.16 = { c4 e4 g4 c4 }
sth.16 = { c4 e4 g4 c4 }

sta.17 = { c''4 e''4 g'4 c''4 }
stb.17 = { c''4 e''4 g'4 c''4 }
stc.17 = { c''4 e''4 g'4 c''4 }
std.17 = { c''4 e''4 g'4 c''4 }
ste.17 = { c''4 e''4 g'4 c''4 }
stf.17 = { c''4 e''4 g'4 c''4 }
stg.17 = { c4 e4 g4 c4 }
sth.17 = { c4 e4 g4 c4 }

sta.18 = { c''4 e''4 g'4 c''4 }
stb.18 = { c''4 e''4 g'4 c''4 }
stc.18 = { c''4 e''4 g'4 c''4 }
std.18 = { c''4 e''4 g'4 c''4 }
ste.18 = { c''4 e''4 g'4 c''4 }
stf.18 = { c''4 e''4 g'4 c''4 }
stg.18 = { c4 e4 g4 c4 }
sth.18 = { c4 e4 g4 c4 }

staPart = { \clef treble \key c \major \time 4/4 \tempo "Slow ballad" 4 = 72 \sta.1 | \sta.2 | \sta.3 | \sta.4 | \sta.5 | \sta.6 | \sta.7 | \sta.8 | \sta.9 | \sta.10 | \sta.11 | \sta.12 | \sta.13 | \sta.14 | \sta.15 | \sta.16 | \sta.17 | \sta.18 | \bar "|." }
stbPart = { \clef treble \key c \major \time 4/4 \stb.1 | \stb.2 | \stb.3 | \stb.4 | \stb.5 | \stb.6 | \stb.7 | \stb.8 | \stb.9 | \stb.10 | \stb.11 | \stb.12 | \stb.13 | \stb.14 | \stb.15 | \stb.16 | \stb.17 | \stb.18 | \bar "|." }
stcPart = { \clef treble \key c \major \time 4/4 \stc.1 | \stc.2 | \stc.3 | \stc.4 | \stc.5 | \stc.6 | \stc.7 | \stc.8 | \stc.9 | \stc.10 | \stc.11 | \stc.12 | \stc.13 | \stc.14 | \stc.15 | \stc.16 | \stc.17 | \stc.18 | \bar "|." }
stdPart = { \clef treble \key c \major \time 4/4 \std.1 | \std.2 | \std.3 | \std.4 | \std.5 | \std.6 | \std.7 | \std.8 | \std.9 | \std.10 | \std.11 | \std.12 | \std.13 | \std.14 | \std.15 | \std.16 | \std.17 | \std.18 | \bar "|." }
stePart = { \clef treble \key c \major \time 4/4 \ste.1 | \ste.2 | \ste.3 | \ste.4 | \ste.5 | \ste.6 | \ste.7 | \ste.8 | \ste.9 | \ste.10 | \ste.11 | \ste.12 | \ste.13 | \ste.14 | \ste.15 | \ste.16 | \ste.17 | \ste.18 | \bar "|." }
stfPart = { \clef treble \key c \major \time 4/4 \stf.1 | \stf.2 | \stf.3 | \stf.4 | \stf.5 | \stf.6 | \stf.7 | \stf.8 | \stf.9 | \stf.10 | \stf.11 | \stf.12 | \stf.13 | \stf.14 | \stf.15 | \stf.16 | \stf.17 | \stf.18 | \bar "|." }
stgPart = { \clef bass \key c \major \time 4/4 \stg.1 | \stg.2 | \stg.3 | \stg.4 | \stg.5 | \stg.6 | \stg.7 | \stg.8 | \stg.9 | \stg.10 | \stg.11 | \stg.12 | \stg.13 | \stg.14 | \stg.15 | \stg.16 | \stg.17 | \stg.18 | \bar "|." }
sthPart = { \clef bass \key c \major \time 4/4 \sth.1 | \sth.2 | \sth.3 | \sth.4 | \sth.5 | \sth.6 | \sth.7 | \sth.8 | \sth.9 | \sth.10 | \sth.11 | \sth.12 | \sth.13 | \sth.14 | \sth.15 | \sth.16 | \sth.17 | \sth.18 | \bar "|." }

\score {
  <<
    \new StaffGroup <<
      \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \staPart
      \new Staff \with { instrumentName = "Oboe" midiInstrument = "oboe" } \stbPart
      \new Staff \with { instrumentName = "Clarinet" midiInstrument = "clarinet" } \stcPart
      \new Staff \with { instrumentName = "Bassoon" midiInstrument = "bassoon" } \stdPart
      \new Staff \with { instrumentName = "Horn" midiInstrument = "french horn" } \stePart
      \new Staff \with { instrumentName = "Trumpet" midiInstrument = "trumpet" } \stfPart
      \new Staff \with { instrumentName = "Trombone" midiInstrument = "trombone" } \stgPart
      \new Staff \with { instrumentName = "Tuba" midiInstrument = "tuba" } \sthPart
    >>
  >>
  \layout {}
  \midi {}
}
