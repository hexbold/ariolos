\version "2.26.0"
\language "english"

\header { title = "Lyrics Shared Staff" tagline = ##f }

% Lyrics under the upper of two voice-role streams sharing a staff; the lower voice has other rhythms.

sop.1 = { e''4 d''4 c''4 d''4 }
alt.1 = { c''4 b'8 a'8 g'2 }
sop.2 = { e''4. f''8 g''2 }
alt.2 = { c''2 c''4 b'4 }
sop.3 = { a''4 g''4 f''4( e''4) }
alt.3 = { c''1 }
sop.4 = { d''2 c''2 }
alt.4 = { b'2 g'2 }

sop = {
  \voiceOne \clef treble \key c \major \time 4/4
  \sop.1 | \sop.2 | \sop.3 | \sop.4 | \bar "|."
}
alt = {
  \voiceTwo \clef treble \key c \major \time 4/4
  \alt.1 | \alt.2 | \alt.3 | \alt.4 | \bar "|."
}

verseOne = \lyricmode {
  Glo -- ry to the morn -- ing light, shin -- ing on __ the sea.
}

\score {
  <<
    \new Staff \with { midiInstrument = "choir aahs" } << \new Voice = "sop" \sop \new Voice = "alt" \alt >>
    \new Lyrics \lyricsto "sop" \verseOne
  >>
  \layout {}
  \midi {}
}
