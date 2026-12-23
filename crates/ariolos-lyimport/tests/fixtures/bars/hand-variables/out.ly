\version "2.26.0"
\language "english"

\header {
  title = "Hand Variables"
  tagline = ##f
}

% A two-staff piece written without bar variables: one music variable
% per hand, bar checks after every bar.

upper.1 = { r2.. d'8                                                                                              }
lower.1 = { \tuplet 3/2 { g8 a8 b8 } \tuplet 3/2 { c'8 b8 a8 } \tuplet 3/2 { g8 a8 b8 } \tuplet 3/2 { c'8 b8 a8 } }

% the scale
upper.2 = { g'4. a'8                                            b'8 c''8                  d''8 e''8                 }
lower.2 = { \tuplet 3/2 { g8 fs8 e8 } \tuplet 3/2 { d8 e8 fs8 } \tuplet 3/2 { g8 fs8 e8 } \tuplet 3/2 { d8 e8 fs8 } }

% back down
upper.3 = { fs''4. e''8                                               d''4. c''8                                               }
lower.3 = { \tuplet 3/2 { d,8 e,8 fs,8 } \tuplet 3/2 { g,8 fs,8 e,8 } \tuplet 3/2 { d,8 e,8 fs,8 } \tuplet 3/2 { g,8 a,8 b,8 } }

% held over
upper.4 = { b'2( a'2) }
lower.4 = { <g, d g>1 }

upper = {
  % right hand
  \clef treble \key g \major \time 4/4 \tempo 4 = 90 \sectionLabel "Moderato"
  \upper.1 | \upper.2 | \upper.3 | \upper.4 |
  % end of the melody
}

lower = { \clef bass \key g \major \time 4/4 \lower.1 | \lower.2 | \lower.3 | \lower.4 | }

\score {
  \new PianoStaff \with { instrumentName = "Piano" midiInstrument = "acoustic grand" } <<
    \new Staff = "upper" \upper
    \new Staff = "lower" \lower
  >>
  \layout {}
  \midi {}
}
