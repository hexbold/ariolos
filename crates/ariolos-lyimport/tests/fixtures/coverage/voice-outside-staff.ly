% expect: file.score
\version "2.26.0"
\language "english"

\header { title = "voice-outside-staff" tagline = ##f }

% A voice outside a staff.

mel.1 = { c''1 }
mel.2 = { d''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Voice = "mel" \mel
  \layout {}
  \midi {}
}
