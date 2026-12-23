\version "2.26.0"
\language "english"

\header { title = "Marks at Slur Ends" tagline = ##f }

% Marks on the first or last note of a slur, on the slur's side. Over a step or a small leap
% the mark stands outside the slur, over its end. Over a large leap the slur leaves its note
% steeply: there the slur's end stands beyond the mark and the mark keeps its place at the
% note (bars 1 to 6), instead of standing above the slur's hump.
% Bar 7: steps and a fifth. Bar 8: stems up, slur and accent below.

mel.1 = { c''4->( ef'''4) c''4->( e'''4) }
mel.2 = { c''4->( bf''4) c''4-^( ef'''4) }
mel.3 = { c''4-1( ef'''4-5) c''4-.( ef'''4) }
mel.4 = { c''4->( ef'''4 d'''4 c'''4) }
mel.5 = { c''8->( ef'''8 d'''8 c'''8) d''4->( bf''4) }
mel.6 = { ef'''4( c''4->) e'''4( c''4-3) }
mel.7 = { c''4->( d''4) c''4->( g''4) }
mel.8 = { g'4->( bf4) a'4->( c'4) }
mel.9 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \mel.9 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
