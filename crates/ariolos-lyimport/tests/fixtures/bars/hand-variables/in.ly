\version "2.24.0"
\language "english"

\header {
  title = "Hand Variables"
  tagline = ""
}

% A two-staff piece written without bar variables: one music variable
% per hand, bar checks after every bar.

upper = {
  % right hand
  \clef treble
  \key g \major
  \time 4/4
  \tempo 4 = 90
  \mark "Moderato"
  r2.. d'8 |
  % the scale
  g'4. a'8 b' c'' d'' e'' |
  fs''4. e''8 d''4. c''8 | % back down
  b'2(
  % held over
  a'2) |
  % end of the melody
}

lower = {
  \clef bass
  \key g \major
  \time 4/4
  \times 2/3 { g8 a b } \times 2/3 { c' b a } \times 2/3 { g a b } \times 2/3 { c' b a } |
  \times 2/3 { g fs e } \times 2/3 { d e fs } \times 2/3 { g fs e } \times 2/3 { d e fs } |
  \times 2/3 { d, e, fs, } \times 2/3 { g, fs, e, } \times 2/3 { d, e, fs, } \times 2/3 { g, a, b, } |
  <g, d g>1 |
}

\score {
  \new PianoStaff \with { instrumentName = "Piano" }
  <<
    \new Staff = "upper" \upper
    \new Staff = "lower" \lower
  >>
  \layout { }
  \midi { }
}
