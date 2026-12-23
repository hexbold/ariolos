\version "2.26.0"
\language "english"

\header { title = "Tie From A Dotted Chord Before A Sign" tagline = ##f }

% A tie between the heads of a dotted chord into a chord that prints a sign on another head:
% it starts after the chord's dots and ends before the sign, and the spacing keeps its least
% length from where it starts, so it never shrinks to a stub between the dot and the sign
% (notation-recheck-3-2). Bars 1, 3 to 5: a dotted quarter to an eighth, the sign above or
% below the tied head. Bar 2: a dotted half to a quarter. Bar 6: bar 1 without the signs.

pn.1 = { <c'' e''~ g''>4. <cs'' e'' g''>8 <a' c''~ e''>4. <as' c'' e''>8 }
pn.2 = { <c'' e''~ g''>2. <cs'' e'' g''>4 }
pn.3 = { <f' a'~ c''>4. <fs' a' c''>8 <g' b'~ d''>4. <g' b' ds''>8 }
pn.4 = { <c'' e''~ g''>4. <c'' e'' gs''>8 <e' g'~ b'>4. <ef' g' b'>8 }
pn.5 = { <c'' e''~ g''>4. <cs'' e'' g''>8 <a' c''~ e''>4. <as' c'' e''>8 }
pn.6 = { <c'' e''~ g''>4. <c'' e'' g''>8 <a' c''~ e''>4. <a' c'' e''>8 }

piano = {
  \clef treble \key c \major \time 4/4
  \pn.1 | \pn.2 | \pn.3 | \pn.4 | \pn.5 | \pn.6 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \piano
  \layout {}
  \midi {}
}
