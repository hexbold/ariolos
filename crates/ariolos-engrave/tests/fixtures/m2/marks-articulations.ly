\version "2.26.0"
\language "english"

\header { title = "Articulations" tagline = ##f }

% Articulations on every head position, both stem directions, forced sides, chords, beams.

mel.1 = { c'4-. d'4-- e'4-> f'4-^ }
mel.2 = { g'4-. a'4-- b'4-. c''4-. }
mel.3 = { d''4-. e''4-- f''4-> g''4-. }
mel.4 = { a''4-. b''4-- c'''4-> d'''4-^ }
mel.5 = { c''4^. e'4^- b'4_> g'4^> }
mel.6 = { <c' e' g'>4-. <e' g' c''>4-> <a' c'' e''>4-- <f'' a'' c'''>4-. }
mel.7 = { c''8-. d''8-. e''8-. f''8-. g'8-> a'8-> b'8-- c''8-- }
mel.8 = { e'4-! a'4-_ d''4-! g''4-_ }
mel.9 = { c''2-> f'2-- }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \mel.9 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
