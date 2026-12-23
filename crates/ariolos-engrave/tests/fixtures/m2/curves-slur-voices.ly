\version "2.26.0"
\language "english"

\header { title = "Slurs in Voices" tagline = ##f }

% Slurs with stems up, down and mixed in two voices of a bar (voice one above, voice two below), on chords, and on voice-role streams.

up.1 = { << { e''4( d''4 c''2) } \\ { c'4( d'4 e'2) } >> }
up.2 = { << { g''8( f''8 e''8 d''8 c''2) } \\ { e'2( g'2) } >> }
up.3 = { <c'' e''>4( <d'' f''>4 <e'' g''>4 <c'' e''>4) }
up.4 = { <e' g'>4( <f' a'>4 <g' b'>4 <e' g'>4) }
up.5 = { << { c''4( b'4 a'4 g'4) } \\ { e'4( g'4 f'4 e'4) } >> }
up.6 = { c''1 }

sop.1 = { e''4( f''4 g''2) }
alt.1 = { c''4( d''4 e''2) }
sop.2 = { a''4( g''4 f''4 e''4) }
alt.2 = { f''4( e''4 d''4 c''4) }
sop.3 = { d''2( c''2) }
alt.3 = { b'2( g'2) }
sop.4 = { g''8( a''8 g''8 f''8 e''4 d''4) }
alt.4 = { e''4( c''4 b'8 a'8 g'4) }
sop.5 = { c''4( e''4 g''4 c'''4) }
alt.5 = { a'4( c''4 e''4 g''4) }
sop.6 = { c'''1 }
alt.6 = { e''1 }

up = {
  \clef treble \key c \major \time 4/4
  \up.1 | \up.2 | \up.3 | \up.4 | \up.5 | \up.6 | \bar "|."
}
sop = {
  \voiceOne \clef treble \key c \major \time 4/4
  \sop.1 | \sop.2 | \sop.3 | \sop.4 | \sop.5 | \sop.6 | \bar "|."
}
alt = {
  \voiceTwo \clef treble \key c \major \time 4/4
  \alt.1 | \alt.2 | \alt.3 | \alt.4 | \alt.5 | \alt.6 | \bar "|."
}

\score {
  <<
    \new Staff \with { midiInstrument = "acoustic grand" } \up
    \new Staff \with { midiInstrument = "choir aahs" } << \new Voice = "sop" \sop \new Voice = "alt" \alt >>
  >>
  \layout {}
  \midi {}
}
