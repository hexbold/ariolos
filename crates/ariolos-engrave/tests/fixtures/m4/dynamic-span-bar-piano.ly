\version "2.26.0"
\language "english"

\header { title = "Dynamic at a Span Bar Line" tagline = ##f }

% Piano staff: the bar lines run through the gap between the staves, where the dynamics of the
% upper staff stand. A dynamic on a bar's first note (bar 2), first chord (bar 3), first rest
% and last note (bar 4), and on a whole-bar rest in a bar of whole-bar rests (bar 5) keeps
% clear of the bar lines: the bar gives the room and the dynamic stays centred on its note.

upper.1 = { e''4 d''4 c''4 d''4 }
lower.1 = { c4 g4 e4 g4 }

upper.2 = { e''4\pp c''8 a'8 <a' c''>2 }
lower.2 = { a,8 e8 a8 e8 a,8 e8 a8 e8 }

upper.3 = { <a' c'' e''>4\mf g''4 e''2 }
lower.3 = { a,2 e2 }

upper.4 = { r4\ppp e''4 d''4 c''8. c''16\fff }
lower.4 = { a,2 e2 }

upper.5 = { R1\ppp }
lower.5 = { R1 }

upper.6 = { <a' c'' e''>1\fff }
lower.6 = { <a,, a,>1 }

upper = {
  \clef treble \key a \minor \time 4/4
  \upper.1 | \upper.2 | \upper.3 | \upper.4 | \upper.5 | \upper.6 | \bar "|."
}
lower = {
  \clef bass \key a \minor \time 4/4
  \lower.1 | \lower.2 | \lower.3 | \lower.4 | \lower.5 | \lower.6 | \bar "|."
}

\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff \upper
    \new Staff \lower
  >>
  \layout {}
  \midi {}
}
