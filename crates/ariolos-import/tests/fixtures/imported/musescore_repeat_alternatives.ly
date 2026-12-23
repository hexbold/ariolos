\version "2.26.0"
\language "english"

% ============================================================================
%                         COMPOSITION NOTES
% ============================================================================
% Style:       Imported from MusicXML
% Key:         C major
% Time:        4/4
% Tempo:       not stated
% Instruments: Piano
% Form:        3 bars

\header {
  tagline = ##f
}

% === BAR 1 ===
piano.1 = { \clef treble \key c \major \time 4/4 c'1 }

% === BAR 2 ===
piano.2 = { d'1 }

% === BAR 3 ===
piano.3 = { e'1 }

piano = { \repeat volta 2 { \piano.1 | } \alternative { { \piano.2 | } { \piano.3 | } } }

\score {
  <<
    \new Staff = "piano" \with { instrumentName = "Piano" midiInstrument = "acoustic grand" } \piano
  >>
  \layout {}
  \midi {}
}
