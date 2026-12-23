\version "2.26.0"
\language "english"

\header { title = "Seven Accidentals" tagline = ##f }

% Seven sharps and seven flats, a double bar before each change.

mel.1 = { cs'4 ds'4 es'4 fs'4 }
mel.2 = { fs'4 gs'4 as'4 b'4 }
mel.3 = { cf''4 bf'4 af'4 gf'4 }
mel.4 = { gf'4 af'4 bf'4 cf''4 }
mel.5 = { ds'4 es'4 fs'4 gs'4 }
mel.6 = { af'4 bf'4 cf''4 df''4 }
mel.7 = { ef'4 f'4 gf'4 af'4 }

mel = {
  \clef treble \key cs \major \time 4/4
  \mel.1 | \bar "||" \key fs \major \mel.2 | \bar "||" \key cf \major \mel.3 | \bar "||"
  \key gf \major \mel.4 | \bar "||" \key ds \minor \mel.5 | \bar "||"
  \key af \minor \mel.6 | \bar "||" \key ef \minor \mel.7 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
