\version "2.26.0"
\language "english"

\header { title = "Tied Pairs At Line Starts" tagline = ##f }

% Two voices on one staff. Bars 2 to 7 start with c-flat tied over the bar line beside a struck
% c; bars 9 to 12 start with c-sharp and c both tied over the bar line. Where such a bar starts
% a line, both heads print their sign (as they do within a line when one of them is struck).

up.1 = { c''4 d''8 e''8 f''8 e''8 d''4 }
lo.1 = { a'4 b'8 a'8 g'8 a'8 cf''4~ }

up.2 = { c''4 d''8 e''8 f''8 e''8 d''4 }
lo.2 = { cf''4 b'8 a'8 g'8 a'8 cf''4~ }

up.3 = { c''4 d''8 e''8 f''8 e''8 d''4 }
lo.3 = { cf''4 b'8 a'8 g'8 a'8 cf''4~ }

up.4 = { c''4 d''8 e''8 f''8 e''8 d''4 }
lo.4 = { cf''4 b'8 a'8 g'8 a'8 cf''4~ }

up.5 = { c''4 d''8 e''8 f''8 e''8 d''4 }
lo.5 = { cf''4 b'8 a'8 g'8 a'8 cf''4~ }

up.6 = { c''4 d''8 e''8 f''8 e''8 d''4 }
lo.6 = { cf''4 b'8 a'8 g'8 a'8 cf''4~ }

up.7 = { c''4 d''8 e''8 f''8 e''8 d''4 }
lo.7 = { cf''4 b'8 a'8 g'8 a'8 b'4 }

up.8 = { e''4 f''8 g''8 f''8 e''8 cs''4~ }
lo.8 = { g'4 a'8 b'8 a'8 g'8 c''4~ }

up.9 = { cs''4 f''8 g''8 f''8 e''8 cs''4~ }
lo.9 = { c''4 a'8 b'8 a'8 g'8 c''4~ }

up.10 = { cs''4 f''8 g''8 f''8 e''8 cs''4~ }
lo.10 = { c''4 a'8 b'8 a'8 g'8 c''4~ }

up.11 = { cs''4 f''8 g''8 f''8 e''8 cs''4~ }
lo.11 = { c''4 a'8 b'8 a'8 g'8 c''4~ }

up.12 = { cs''4 f''8 g''8 f''8 e''8 d''4 }
lo.12 = { c''4 a'8 b'8 a'8 g'8 g'4 }

upPart = {
  \voiceOne \clef treble \key c \major \time 4/4
  \up.1 | \up.2 | \up.3 | \up.4 | \up.5 | \up.6 | \up.7 | \up.8 | \up.9 | \up.10 | \up.11 | \up.12 | \bar "|."
}
loPart = {
  \voiceTwo \clef treble \key c \major \time 4/4
  \lo.1 | \lo.2 | \lo.3 | \lo.4 | \lo.5 | \lo.6 | \lo.7 | \lo.8 | \lo.9 | \lo.10 | \lo.11 | \lo.12 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } <<
    \new Voice = "upPart" \upPart
    \new Voice = "loPart" \loPart
  >>
  \layout {}
  \midi {}
}
