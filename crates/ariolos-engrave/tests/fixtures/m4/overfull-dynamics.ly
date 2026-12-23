\version "2.26.0"
\language "english"

\header { title = "Dynamics On An Overfull Page" tagline = ##f }

% More staves than the page holds: their ink nearly touches, never overlaps, and the page is
% made longer for the rest. Dynamics of neighbouring staves.

% Staves 1, 3, 5, ...: a note under the staff. Staves 2, 4, 6, ...: a note over it.

sta.1  = { e4\ff   r4 r2 }
stb.1  = { g''4\ff r4 r2 }
stc.1  = { e4\ff   r4 r2 }
std.1  = { g''4\ff r4 r2 }
ste.1  = { e4\ff   r4 r2 }
stf.1  = { g''4\ff r4 r2 }
stg.1  = { e4\ff   r4 r2 }
sth.1  = { g''4\ff r4 r2 }
sti.1  = { e4\ff   r4 r2 }
stj.1  = { g''4\ff r4 r2 }
stk.1  = { e4\ff   r4 r2 }
stl.1  = { g''4\ff r4 r2 }
stm.1  = { e4\ff   r4 r2 }
stn.1  = { g''4\ff r4 r2 }
sto.1  = { e4\ff   r4 r2 }
stp.1  = { g''4\ff r4 r2 }
stq.1  = { e4\ff   r4 r2 }
str.1  = { g''4\ff r4 r2 }
sts.1  = { e4\ff   r4 r2 }
stt.1  = { g''4\ff r4 r2 }
stu.1  = { e4\ff   r4 r2 }
stv.1  = { g''4\ff r4 r2 }
stw.1  = { e4\ff   r4 r2 }
stx.1  = { g''4\ff r4 r2 }
sty.1  = { e4\ff   r4 r2 }
stz.1  = { g''4\ff r4 r2 }
stba.1 = { e4\ff   r4 r2 }
stbb.1 = { g''4\ff r4 r2 }

staPart  = { \clef treble \key c \major \time 4/4 \sta.1 | \bar "|." }
stbPart  = { \clef treble \key c \major \time 4/4 \stb.1 | \bar "|." }
stcPart  = { \clef treble \key c \major \time 4/4 \stc.1 | \bar "|." }
stdPart  = { \clef treble \key c \major \time 4/4 \std.1 | \bar "|." }
stePart  = { \clef treble \key c \major \time 4/4 \ste.1 | \bar "|." }
stfPart  = { \clef treble \key c \major \time 4/4 \stf.1 | \bar "|." }
stgPart  = { \clef treble \key c \major \time 4/4 \stg.1 | \bar "|." }
sthPart  = { \clef treble \key c \major \time 4/4 \sth.1 | \bar "|." }
stiPart  = { \clef treble \key c \major \time 4/4 \sti.1 | \bar "|." }
stjPart  = { \clef treble \key c \major \time 4/4 \stj.1 | \bar "|." }
stkPart  = { \clef treble \key c \major \time 4/4 \stk.1 | \bar "|." }
stlPart  = { \clef treble \key c \major \time 4/4 \stl.1 | \bar "|." }
stmPart  = { \clef treble \key c \major \time 4/4 \stm.1 | \bar "|." }
stnPart  = { \clef treble \key c \major \time 4/4 \stn.1 | \bar "|." }
stoPart  = { \clef treble \key c \major \time 4/4 \sto.1 | \bar "|." }
stpPart  = { \clef treble \key c \major \time 4/4 \stp.1 | \bar "|." }
stqPart  = { \clef treble \key c \major \time 4/4 \stq.1 | \bar "|." }
strPart  = { \clef treble \key c \major \time 4/4 \str.1 | \bar "|." }
stsPart  = { \clef treble \key c \major \time 4/4 \sts.1 | \bar "|." }
sttPart  = { \clef treble \key c \major \time 4/4 \stt.1 | \bar "|." }
stuPart  = { \clef treble \key c \major \time 4/4 \stu.1 | \bar "|." }
stvPart  = { \clef treble \key c \major \time 4/4 \stv.1 | \bar "|." }
stwPart  = { \clef treble \key c \major \time 4/4 \stw.1 | \bar "|." }
stxPart  = { \clef treble \key c \major \time 4/4 \stx.1 | \bar "|." }
styPart  = { \clef treble \key c \major \time 4/4 \sty.1 | \bar "|." }
stzPart  = { \clef treble \key c \major \time 4/4 \stz.1 | \bar "|." }
stbaPart = { \clef treble \key c \major \time 4/4 \stba.1 | \bar "|." }
stbbPart = { \clef treble \key c \major \time 4/4 \stbb.1 | \bar "|." }

\score {
  \new StaffGroup <<
    \new Staff \with { instrumentName = "1" midiInstrument = "violin" } \staPart
    \new Staff \with { instrumentName = "2" midiInstrument = "violin" } \stbPart
    \new Staff \with { instrumentName = "3" midiInstrument = "violin" } \stcPart
    \new Staff \with { instrumentName = "4" midiInstrument = "violin" } \stdPart
    \new Staff \with { instrumentName = "5" midiInstrument = "violin" } \stePart
    \new Staff \with { instrumentName = "6" midiInstrument = "violin" } \stfPart
    \new Staff \with { instrumentName = "7" midiInstrument = "violin" } \stgPart
    \new Staff \with { instrumentName = "8" midiInstrument = "violin" } \sthPart
    \new Staff \with { instrumentName = "9" midiInstrument = "violin" } \stiPart
    \new Staff \with { instrumentName = "10" midiInstrument = "violin" } \stjPart
    \new Staff \with { instrumentName = "11" midiInstrument = "violin" } \stkPart
    \new Staff \with { instrumentName = "12" midiInstrument = "violin" } \stlPart
    \new Staff \with { instrumentName = "13" midiInstrument = "violin" } \stmPart
    \new Staff \with { instrumentName = "14" midiInstrument = "violin" } \stnPart
    \new Staff \with { instrumentName = "15" midiInstrument = "violin" } \stoPart
    \new Staff \with { instrumentName = "16" midiInstrument = "violin" } \stpPart
    \new Staff \with { instrumentName = "17" midiInstrument = "violin" } \stqPart
    \new Staff \with { instrumentName = "18" midiInstrument = "violin" } \strPart
    \new Staff \with { instrumentName = "19" midiInstrument = "violin" } \stsPart
    \new Staff \with { instrumentName = "20" midiInstrument = "violin" } \sttPart
    \new Staff \with { instrumentName = "21" midiInstrument = "violin" } \stuPart
    \new Staff \with { instrumentName = "22" midiInstrument = "violin" } \stvPart
    \new Staff \with { instrumentName = "23" midiInstrument = "violin" } \stwPart
    \new Staff \with { instrumentName = "24" midiInstrument = "violin" } \stxPart
    \new Staff \with { instrumentName = "25" midiInstrument = "violin" } \styPart
    \new Staff \with { instrumentName = "26" midiInstrument = "violin" } \stzPart
    \new Staff \with { instrumentName = "27" midiInstrument = "violin" } \stbaPart
    \new Staff \with { instrumentName = "28" midiInstrument = "violin" } \stbbPart
  >>
  \layout {}
  \midi {}
}
