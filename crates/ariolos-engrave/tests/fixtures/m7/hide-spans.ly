\version "2.26.0"
\language "english"

\header { title = "Hide Spans" tagline = ##f }

% Resting staves that print something: a dynamic on a rest and a fermata on a whole-bar rest (horn), a hairpin over rests (trumpet), a slur over rests (clarinet), a pedal held after the piano's last chord.

fl.1 = { c''4 e''4 g''4 e''4 }
hn.1 = { g'1 }
tp.1 = { c''1 }
cl.1 = { e'1 }
upper.1 = { <e' g' c''>1 }
lower.1 = { c1 }
pedal.1 = { s1\sustainOn }

fl.2 = { f''4 a''4 c'''4 a''4 }
hn.2 = { R1 }
tp.2 = { R1 }
cl.2 = { R1 }
upper.2 = { <f' a' c''>1 }
lower.2 = { f,1 }
pedal.2 = { s1 }

fl.3 = { g''4 f''4 e''4 d''4 }
hn.3 = { R1 }
tp.3 = { R1 }
cl.3 = { R1 }
upper.3 = { R1 }
lower.3 = { R1 }
pedal.3 = { s1 }

fl.4 = { c''2 g''2 }
hn.4 = { R1 }
tp.4 = { R1 }
cl.4 = { R1 }
upper.4 = { R1 }
lower.4 = { R1 }
pedal.4 = { s1 }

fl.5 = { a''4 g''4 f''4 e''4 }
hn.5 = { R1 }
tp.5 = { c''1\< }
cl.5 = { g'1( }
upper.5 = { R1 }
lower.5 = { R1 }
pedal.5 = { s1 }

fl.6 = { d''4 e''4 f''4 g''4 }
hn.6 = { R1 }
tp.6 = { R1 }
cl.6 = { R1 }
upper.6 = { R1 }
lower.6 = { R1 }
pedal.6 = { s1 }

fl.7 = { c''4 e''4 g''4 e''4 }
hn.7 = { R1 }
tp.7 = { R1 }
cl.7 = { R1 }
upper.7 = { R1 }
lower.7 = { R1 }
pedal.7 = { s1 }

fl.8 = { f''4 a''4 c'''4 a''4 }
hn.8 = { R1 }
tp.8 = { R1 }
cl.8 = { R1 }
upper.8 = { R1 }
lower.8 = { R1 }
pedal.8 = { s1 }

fl.9 = { g''4 f''4 e''4 d''4 }
hn.9 = { R1 }
tp.9 = { R1 }
cl.9 = { R1 }
upper.9 = { R1 }
lower.9 = { R1 }
pedal.9 = { s2 s2\sustainOff }

fl.10 = { c''2 g''2 }
hn.10 = { r2\mf r2 }
tp.10 = { R1 }
cl.10 = { R1 }
upper.10 = { R1 }
lower.10 = { R1 }
pedal.10 = { s1 }

fl.11 = { a''4 g''4 f''4 e''4 }
hn.11 = { R1 }
tp.11 = { r1\! }
cl.11 = { R1 }
upper.11 = { R1 }
lower.11 = { R1 }
pedal.11 = { s1 }

fl.12 = { d''4 e''4 f''4 g''4 }
hn.12 = { R1 }
tp.12 = { R1 }
cl.12 = { R1 }
upper.12 = { R1 }
lower.12 = { R1 }
pedal.12 = { s1 }

fl.13 = { c''4 e''4 g''4 e''4 }
hn.13 = { R1 }
tp.13 = { R1 }
cl.13 = { c''1) }
upper.13 = { R1 }
lower.13 = { R1 }
pedal.13 = { s1 }

fl.14 = { f''4 a''4 c'''4 a''4 }
hn.14 = { R1 }
tp.14 = { R1 }
cl.14 = { R1 }
upper.14 = { R1 }
lower.14 = { R1 }
pedal.14 = { s1 }

fl.15 = { g''4 f''4 e''4 d''4 }
hn.15 = { R1 }
tp.15 = { R1 }
cl.15 = { R1 }
upper.15 = { R1 }
lower.15 = { R1 }
pedal.15 = { s1 }

fl.16 = { c''2 g''2 }
hn.16 = { R1 }
tp.16 = { R1 }
cl.16 = { R1 }
upper.16 = { R1 }
lower.16 = { R1 }
pedal.16 = { s1 }

fl.17 = { a''4 g''4 f''4 e''4 }
hn.17 = { R1 }
tp.17 = { R1 }
cl.17 = { R1 }
upper.17 = { R1 }
lower.17 = { R1 }
pedal.17 = { s1 }

fl.18 = { d''4 e''4 f''4 g''4 }
hn.18 = { R1\fermata }
tp.18 = { R1 }
cl.18 = { R1 }
upper.18 = { R1 }
lower.18 = { R1 }
pedal.18 = { s1 }

fl = {
  \clef treble \key c \major \time 4/4
  \fl.1 | \fl.2 | \fl.3 | \fl.4 | \fl.5 | \fl.6 |
  \fl.7 | \fl.8 | \fl.9 | \fl.10 | \fl.11 | \fl.12 |
  \fl.13 | \fl.14 | \fl.15 | \fl.16 | \fl.17 | \fl.18 |
  \bar "|."
}
hn = {
  \clef treble \key c \major \time 4/4
  \hn.1 | \hn.2 | \hn.3 | \hn.4 | \hn.5 | \hn.6 |
  \hn.7 | \hn.8 | \hn.9 | \hn.10 | \hn.11 | \hn.12 |
  \hn.13 | \hn.14 | \hn.15 | \hn.16 | \hn.17 | \hn.18 |
  \bar "|."
}
tp = {
  \clef treble \key c \major \time 4/4
  \tp.1 | \tp.2 | \tp.3 | \tp.4 | \tp.5 | \tp.6 |
  \tp.7 | \tp.8 | \tp.9 | \tp.10 | \tp.11 | \tp.12 |
  \tp.13 | \tp.14 | \tp.15 | \tp.16 | \tp.17 | \tp.18 |
  \bar "|."
}
cl = {
  \clef treble \key c \major \time 4/4
  \cl.1 | \cl.2 | \cl.3 | \cl.4 | \cl.5 | \cl.6 |
  \cl.7 | \cl.8 | \cl.9 | \cl.10 | \cl.11 | \cl.12 |
  \cl.13 | \cl.14 | \cl.15 | \cl.16 | \cl.17 | \cl.18 |
  \bar "|."
}
upper = {
  \clef treble \key c \major \time 4/4
  \upper.1 | \upper.2 | \upper.3 | \upper.4 | \upper.5 | \upper.6 |
  \upper.7 | \upper.8 | \upper.9 | \upper.10 | \upper.11 | \upper.12 |
  \upper.13 | \upper.14 | \upper.15 | \upper.16 | \upper.17 | \upper.18 |
  \bar "|."
}
lower = {
  \clef bass \key c \major \time 4/4
  \lower.1 | \lower.2 | \lower.3 | \lower.4 | \lower.5 | \lower.6 |
  \lower.7 | \lower.8 | \lower.9 | \lower.10 | \lower.11 | \lower.12 |
  \lower.13 | \lower.14 | \lower.15 | \lower.16 | \lower.17 | \lower.18 |
  \bar "|."
}
pianoPedal = {
  \time 4/4
  \pedal.1 | \pedal.2 | \pedal.3 | \pedal.4 | \pedal.5 | \pedal.6 |
  \pedal.7 | \pedal.8 | \pedal.9 | \pedal.10 | \pedal.11 | \pedal.12 |
  \pedal.13 | \pedal.14 | \pedal.15 | \pedal.16 | \pedal.17 | \pedal.18 |
  \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } \fl
    \new Staff \with { instrumentName = "Horn" shortInstrumentName = "Hn." midiInstrument = "french horn" } \hn
    \new Staff \with { instrumentName = "Trumpet" shortInstrumentName = "Tpt." midiInstrument = "trumpet" } \tp
    \new Staff \with { instrumentName = "Clarinet" shortInstrumentName = "Cl." midiInstrument = "clarinet" } \cl
    \new PianoStaff \with { instrumentName = "Piano" shortInstrumentName = "Pno." midiInstrument = "acoustic grand" } <<
      \new Staff \upper
      \new Staff << \new Voice = "leftHand" \lower \new Voice = "pedalControl" \pianoPedal >>
    >>
  >>
  \layout {}
  \midi {}
}
