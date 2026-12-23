\version "2.26.0"
\language "english"

\header {
  title = "Sections"
  tagline = ##f
}

% ==================== FLUTE ====================
% Flute: descant over the tutti only.
% === BAR 1 === Intro: tacet
fl.1 = { R1 }
% === BAR 2 === Tutti: melody an octave above (descant)
fl.2 = { c'''1 }

% ==================== OBOE ====================
% === BAR 1 === Intro: tacet
ob.1 = { R1 }
% === BAR 2 === Tutti: harmony a third below
ob.2 = { a''1 }

% ==================== HORN ====================
% === BAR 1 === Intro: horn call
hn.1 = { c'2 g'2 }
% === BAR 2 === Tutti
hn.2 = { c'1 }

flute = { \clef treble \key c \major \time 4/4 \fl.1 | \fl.2 | }
oboe = { \clef treble \key c \major \time 4/4 \ob.1 | \ob.2 | }
horn = { \clef treble \key c \major \time 4/4 \hn.1 | \hn.2 | }

\score {
  <<
    \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \flute
    \new Staff \with { instrumentName = "Oboe" midiInstrument = "oboe" } \oboe
    \new Staff \with { instrumentName = "Horn" midiInstrument = "french horn" } \horn
  >>
  \layout {}
  \midi {}
}
