\version "2.26.0"
\language "english"

\header {
  title = "Changing Meter"
  tagline = ##f
}

% key, meters and the end bar line for both hands
% the last bar is shorter

upper.1 = { g'4 a'4 b'4 }
lower.1 = { g,2.        }

upper.2 = { c''2. }
lower.2 = { e,2.  }

% the short bar
upper.3 = { d''2 }
lower.3 = { d,2  }

upper = { \clef treble \key g \major \time 3/4 \upper.1 | \upper.2 | \time 2/4 \upper.3 | \bar "|." }

lower = { \clef bass \key g \major \time 3/4 \lower.1 | \lower.2 | \time 2/4 \lower.3 | \bar "|." }

\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff = "upper" \upper
    \new Staff = "lower" \lower
  >>
  \layout {}
  \midi {}
}
