% expect: drummode
% what: drums:drum_staff
\version "2.26.0"
\language "english"

\header { title = "pitched-on-drumstaff" tagline = ##f }

% Pitched bars on a drum staff.

mel.1 = { c''1 }
mel.2 = { d''1 }

mel = {
  \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new DrumStaff \with { instrumentName = "Drums" } \mel
  \layout {}
  \midi {}
}
