\version "2.26.0"
\language "english"

\header {
  title = "Sixteen Staves"
  tagline = ##f
}

% Sixteen staves, fifteen instruments: without the mapping LilyPond's channels wrap around and
% the sixteenth staff plays the first one's instrument.

staffA.1 = { c'1 }
staffB.1 = { c'1 }
staffC.1 = { c'1 }
staffD.1 = { c'1 }
staffE.1 = { c'1 }
staffF.1 = { c'1 }
staffG.1 = { c'1 }
staffH.1 = { c'1 }
staffI.1 = { c'1 }
staffJ.1 = { c'1 }
staffK.1 = { c'1 }
staffL.1 = { c'1 }
staffM.1 = { c'1 }
staffN.1 = { c'1 }
staffO.1 = { c'1 }
staffP.1 = { c'1 }

staffA = { \clef treble \key c \major \time 4/4 \staffA.1 | \bar "|." }
staffB = { \clef treble \key c \major \time 4/4 \staffB.1 | \bar "|." }
staffC = { \clef treble \key c \major \time 4/4 \staffC.1 | \bar "|." }
staffD = { \clef treble \key c \major \time 4/4 \staffD.1 | \bar "|." }
staffE = { \clef treble \key c \major \time 4/4 \staffE.1 | \bar "|." }
staffF = { \clef treble \key c \major \time 4/4 \staffF.1 | \bar "|." }
staffG = { \clef treble \key c \major \time 4/4 \staffG.1 | \bar "|." }
staffH = { \clef treble \key c \major \time 4/4 \staffH.1 | \bar "|." }
staffI = { \clef treble \key c \major \time 4/4 \staffI.1 | \bar "|." }
staffJ = { \clef treble \key c \major \time 4/4 \staffJ.1 | \bar "|." }
staffK = { \clef treble \key c \major \time 4/4 \staffK.1 | \bar "|." }
staffL = { \clef treble \key c \major \time 4/4 \staffL.1 | \bar "|." }
staffM = { \clef treble \key c \major \time 4/4 \staffM.1 | \bar "|." }
staffN = { \clef treble \key c \major \time 4/4 \staffN.1 | \bar "|." }
staffO = { \clef treble \key c \major \time 4/4 \staffO.1 | \bar "|." }
staffP = { \clef treble \key c \major \time 4/4 \staffP.1 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "P1" shortInstrumentName = "P1" midiInstrument = "flute" } \staffA
    \new Staff \with { instrumentName = "P2" shortInstrumentName = "P2" midiInstrument = "oboe" } \staffB
    \new Staff \with { instrumentName = "P3" shortInstrumentName = "P3" midiInstrument = "clarinet" } \staffC
    \new Staff \with { instrumentName = "P4" shortInstrumentName = "P4" midiInstrument = "bassoon" } \staffD
    \new Staff \with { instrumentName = "P5" shortInstrumentName = "P5" midiInstrument = "french horn" } \staffE
    \new Staff \with { instrumentName = "P6" shortInstrumentName = "P6" midiInstrument = "trumpet" } \staffF
    \new Staff \with { instrumentName = "P7" shortInstrumentName = "P7" midiInstrument = "trombone" } \staffG
    \new Staff \with { instrumentName = "P8" shortInstrumentName = "P8" midiInstrument = "tuba" } \staffH
    \new Staff \with { instrumentName = "P9" shortInstrumentName = "P9" midiInstrument = "timpani" } \staffI
    \new Staff \with { instrumentName = "P10" shortInstrumentName = "P10" midiInstrument = "violin" } \staffJ
    \new Staff \with { instrumentName = "P11" shortInstrumentName = "P11" midiInstrument = "viola" } \staffK
    \new Staff \with { instrumentName = "P12" shortInstrumentName = "P12" midiInstrument = "cello" } \staffL
    \new Staff \with { instrumentName = "P13" shortInstrumentName = "P13" midiInstrument = "contrabass" } \staffM
    \new Staff \with { instrumentName = "P14" shortInstrumentName = "P14" midiInstrument = "orchestral harp" } \staffN
    \new Staff \with { instrumentName = "P15" shortInstrumentName = "P15" midiInstrument = "celesta" } \staffO
    \new Staff \with { instrumentName = "P16" shortInstrumentName = "P16" midiInstrument = "violin" } \staffP
  >>
  \layout {}
  \midi { \context { \Score midiChannelMapping = #'instrument } }
}
