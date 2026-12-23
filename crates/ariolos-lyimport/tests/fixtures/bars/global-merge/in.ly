\version "2.24.0"
\language "english"

\header { title = "Changing Meter" }

% key, meters and the end bar line for both hands
global = {
  \key g \major \time 3/4 s2.*2
  % the last bar is shorter
  \time 2/4 s2 \bar "|."
}

upper = \relative c'' {
  \clef treble
  g4 a b | c2. |
  % the short bar
  d2 |
}

lower = \relative c {
  \clef bass
  g2. | e2. | d2 |
}

\score {
  \new PianoStaff <<
    \new Staff = "upper" << \global \upper >>
    \new Staff = "lower" << \global \lower >>
  >>
  \layout { }
  \midi { }
}
