\version "2.26.0"
\language "english"

\header { title = "Fingering" tagline = ##f }

% Fingering digits 0 to 9 on notes, on a chord and with a side.
mel.1 = { c''4-0 d''4-1 e''4-2 f''4-3 }
mel.2 = { g''4-4 a''4-5 b''4-6 c'''4-7 }
mel.3 = { c''4-8 d''4-9 <c'' e'' g''>2-0-6-9 }
mel.4 = { c''4^7 d''4_8 e''2 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
