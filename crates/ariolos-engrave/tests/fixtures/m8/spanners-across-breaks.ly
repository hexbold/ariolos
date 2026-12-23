\version "2.26.0"
\language "english"

\header { title = "span" tagline = ##f }

mel.1 = { c''4 d''4 e''4 f''4 }
mel.2 = { c''4 d''4 e''4 f''4 }
mel.3 = { c''4 d''4 e''4 f''4 }
mel.4 = { c''4 d''4 e''4 f''4 }
mel.5 = { c''4 d''4 e''4 f''4 }
mel.6 = { c''4 d''4 e''4 f''4 }
mel.7 = { c''4 d''4 e''4 f''4 }
mel.8 = { c''4\< d''4 e''4( f''4~ }
mel.9 = { f''4) e''4\! d''4\cresc c''4 }
mel.10 = { c''4 d''4 e''4 f''4\f }
mel.11 = { c''4 d''4 e''4 f''4 }
mel.12 = { c''4 d''4 e''4 f''4 }
mel.13 = { c''4 d''4 e''4 f''4 }
mel.14 = { c''4 d''4 e''4 f''4 }
mel.15 = { c''4 d''4 e''4 f''4 }
mel.16 = { c''4\< d''4 e''4( f''4~ }
mel.17 = { f''4) e''4\! d''4\cresc c''4 }
mel.18 = { c''4 d''4 e''4 f''4\f }
mel.19 = { c''4 d''4 e''4 f''4 }
mel.20 = { c''4 d''4 e''4 f''4 }
mel.21 = { c''4 d''4 e''4 f''4 }
mel.22 = { c''4 d''4 e''4 f''4 }
mel.23 = { c''4 d''4 e''4 f''4 }
mel.24 = { c''4\< d''4 e''4( f''4~ }
mel.25 = { f''4) e''4\! d''4\cresc c''4 }
mel.26 = { c''4 d''4 e''4 f''4\f }
mel.27 = { c''4 d''4 e''4 f''4 }
mel.28 = { c''4 d''4 e''4 f''4 }
mel.29 = { c''4 d''4 e''4 f''4 }
mel.30 = { c''4 d''4 e''4 f''4 }
mel.31 = { c''4 d''4 e''4 f''4 }
mel.32 = { c''4 d''4 e''4 f''4 }
mel.33 = { c''4 d''4 e''4 f''4 }
mel.34 = { c''4 d''4 e''4 f''4 }
mel.35 = { c''4 d''4 e''4 f''4 }
mel.36 = { c''4 d''4 e''4 f''4 }
mel.37 = { c''4 d''4 e''4 f''4 }
mel.38 = { c''4 d''4 e''4 f''4 }
mel.39 = { c''4 d''4 e''4 f''4 }
mel.40 = { c''4 d''4 e''4 f''4 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \mel.9 | \mel.10 | \mel.11 | \mel.12 | \mel.13 | \mel.14 | \mel.15 | \mel.16 | \mel.17 | \mel.18 | \mel.19 | \mel.20 | \mel.21 | \mel.22 | \mel.23 | \mel.24 | \mel.25 | \mel.26 | \mel.27 | \mel.28 | \mel.29 | \mel.30 | \mel.31 | \mel.32 | \mel.33 | \mel.34 | \mel.35 | \mel.36 | \mel.37 | \mel.38 | \mel.39 | \mel.40 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
