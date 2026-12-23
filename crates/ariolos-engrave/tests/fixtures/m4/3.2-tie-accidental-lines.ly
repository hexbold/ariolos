\version "2.26.0"
\language "english"

\header { title = "Ties Across Lines" tagline = ##f }

% F minor in eighths; the bar lines after bars 1 to 12 are crossed by ties whose notes carry a sign
% outside the key (bar 5 to 6 a control in the key), so a new line starts with a tied note whose
% accidental is printed again there; notes, chords, naturals, flats and sharps.

mel.1 = { f'4 g'8 af'8 g'8 f'8 g'8 e'8~ }
mel.2 = { e'8 f'8 g'8 af'8 bf'8 c''8 <cf'' df''>4~ }
mel.3 = { <cf'' df''>8 bf'8 af'8 g'8 f'8 g'8 af'8 b'8~ }
mel.4 = { b'8 c''8 d''8 ef''8 f''8 ef''8 d''8 fs''8~ }
mel.5 = { fs''8 g''8 af''8 g''8 f''8 ef''8 df''8 c''8~ }
mel.6 = { c''8 bf'8 af'8 g'8 af'8 bf'8 c''8 d''8~ }
mel.7 = { d''8 ef''8 f''8 ef''8 df''8 c''8 bf'8 a'8~ }
mel.8 = { a'8 bf'8 c''8 df''8 c''8 bf'8 af'8 <e' g'>8~ }
mel.9 = { <e' g'>8 f'8 af'8 c''8 f''8 ef''8 df''8 cf''8~ }
mel.10 = { cf''8 bf'8 af'8 gf'8 f'8 g'8 af'8 e'8~ }
mel.11 = { e'8 f'8 g'8 af'8 bf'8 af'8 g'8 gs'8~ }
mel.12 = { gs'8 a'8 b'8 c''8 df''8 c''8 bf'8 e''8~ }
mel.13 = { e''8 f''8 ef''8 df''8 c''8 bf'8 af'8 g'8 }
mel.14 = { f'1 }

mel = {
  \clef treble \key f \minor \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \mel.9 | \mel.10 | \mel.11 | \mel.12 | \mel.13 | \mel.14 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
