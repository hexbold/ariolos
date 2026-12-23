\version "2.26.0"
\language "english"

% ============================================================================
%                         COMPOSITION NOTES
% ============================================================================
% Style:       Imported from MusicXML
% Key:         C major
% Time:        3/4
% Tempo:       Allegro 4 = 132
% Instruments: Clarinet in Bb, Piano, Drum Set
% Form:        7 bars after a pickup

\header {
  title = "Import Constructs"
  composer = "Test Composer"
  tagline = ##f
}

% === BAR 0 ===
clarinetInBb.0       =           { \clef treble \key c \major \time 3/4 \partial 4 \tempo "Allegro" 4 = 132 g'4 }
pianoUpper.0         =           { \clef treble \key c \major \time 3/4 \partial 4 r4                           }
pianoUpperVoiceTwo.0 =           { \time 3/4 \partial 4 s4                                                      }
pianoLower.0         =           { \clef bass \key c \major \time 3/4 \partial 4 r4                             }
drumSet.0            = \drummode { \time 3/4 \partial 4 r4                                                      }

% === BAR 1 ===
clarinetInBb.1       =           { c''8[(\p\<-. d''8]) e''4~\trill e''4\! }
pianoUpper.1         =           { <fs' a'>2.                             }
pianoUpperVoiceTwo.1 =           { d'2                             cs'4   }
pianoLower.1         =           { d2.\sustainOn                          }
drumSet.1            = \drummode { bd4                 <bd sn>4    sn4    }

% === BAR 2 ===
clarinetInBb.2       =           { \sectionLabel "A" \tuplet 3/2 { f''8\f\fermata e''8 d''8 } \slashedGrace { b'8 } c''2-> \breathe }
pianoUpper.2         =           { \ottava #1 b''2.                                                                                 }
pianoUpperVoiceTwo.2 =           { s2.                                                                                              }
pianoLower.2         =           { g,4\sustainOff                                             \clef treble g'2                      }
drumSet.2            = \drummode { R2.                                                                                              }

% === BAR 3 ===
clarinetInBb.3       =           { R2.            }
pianoUpper.3         =           { \ottava #0 R2. }
pianoUpperVoiceTwo.3 =           { s2.            }
pianoLower.3         =           { \clef bass R2. }
drumSet.3            = \drummode { R2.            }

% === BAR 4 ===
clarinetInBb.4       =           { R2. }
pianoUpper.4         =           { R2. }
pianoUpperVoiceTwo.4 =           { s2. }
pianoLower.4         =           { R2. }
drumSet.4            = \drummode { R2. }

% === BAR 5 ===
clarinetInBb.5       =           { g'2.:32 }
pianoUpper.5         =           { e'2.    }
pianoUpperVoiceTwo.5 =           { s2.     }
pianoLower.5         =           { a,2.    }
drumSet.5            = \drummode { R2.     }

% === BAR 6 ===
clarinetInBb.6       =           { a'2. }
pianoUpper.6         =           { f'2. }
pianoUpperVoiceTwo.6 =           { s2.  }
pianoLower.6         =           { d2.  }
drumSet.6            = \drummode { R2.  }

% === BAR 7 ===
clarinetInBb.7       =           { b'2. }
pianoUpper.7         =           { g'2. }
pianoUpperVoiceTwo.7 =           { s2.  }
pianoLower.7         =           { e2.  }
drumSet.7            = \drummode { R2.  }

clarinetInBbVerseOne = \lyricmode { \set ignoreMelismata = ##t \set stanza = "1" Sing hap -- py days __ }

clarinetInBb = {
  \clarinetInBb.0 | \clarinetInBb.1 | \clarinetInBb.2 | \clarinetInBb.3 |
  \clarinetInBb.4 |
  \repeat volta 2 { \clarinetInBb.5 | } \alternative { { \clarinetInBb.6 | } { \clarinetInBb.7 | } }
  \bar "|."
}

pianoUpper = {
  \pianoUpper.0 | \pianoUpper.1 | \pianoUpper.2 | \pianoUpper.3 |
  \pianoUpper.4 |
  \repeat volta 2 { \pianoUpper.5 | } \alternative { { \pianoUpper.6 | } { \pianoUpper.7 | } }
  \bar "|."
}

pianoUpperVoiceTwo = {
  \pianoUpperVoiceTwo.0 | \pianoUpperVoiceTwo.1 | \pianoUpperVoiceTwo.2 | \pianoUpperVoiceTwo.3 |
  \pianoUpperVoiceTwo.4 |
  \repeat volta 2 { \pianoUpperVoiceTwo.5 | } \alternative {
    { \pianoUpperVoiceTwo.6 | }
    { \pianoUpperVoiceTwo.7 | }
  }
  \bar "|."
}

pianoLower = {
  \pianoLower.0 | \pianoLower.1 | \pianoLower.2 | \pianoLower.3 |
  \pianoLower.4 |
  \repeat volta 2 { \pianoLower.5 | } \alternative { { \pianoLower.6 | } { \pianoLower.7 | } }
  \bar "|."
}

drumSet = {
  \drumSet.0 | \drumSet.1 | \drumSet.2 | \drumSet.3 |
  \drumSet.4 |
  \repeat volta 2 { \drumSet.5 | } \alternative { { \drumSet.6 | } { \drumSet.7 | } }
  \bar "|."
}

\score {
  <<
    \new Staff = "clarinetInBb" \with { instrumentName = "Clarinet in Bb" shortInstrumentName = "Cl." midiInstrument = "clarinet" } \new Voice = "clarinetInBb" \clarinetInBb
    \new Lyrics \lyricsto "clarinetInBb" \clarinetInBbVerseOne
    \new PianoStaff \with { instrumentName = "Piano" } <<
      \new Staff = "pianoUpper" \with { midiInstrument = "acoustic grand" } <<
        \new Voice = "pianoUpper" { \voiceOne \pianoUpper }
        \new Voice = "pianoUpperVoiceTwo" { \voiceTwo \pianoUpperVoiceTwo }
      >>
      \new Staff = "pianoLower" \with { midiInstrument = "acoustic grand" } \pianoLower
    >>
    \new DrumStaff = "drumSet" \with { instrumentName = "Drum Set" } \drumSet
  >>
  \layout {}
  \midi {}
}
