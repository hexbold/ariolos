\version "2.26.0"
\language "english"

\header { title = "Odd Groups" tagline = ##f }

% Two named groups of three staves each: the group name is centred on the middle staff, where its own name stands.

fl.1 = { c''4 e''4 g''4 e''4 }
ob.1 = { c''2 g''2 }
cl.1 = { g'4. e'8 c'2 }
sop.1 = { c''2 g''2 }
alt.1 = { c'4 e'4 g'4 e'4 }
bas.1 = { c1 }

fl.2 = { f''2 c'''2 }
ob.2 = { f''4 a''4 c'''4 a''4 }
cl.2 = { f'4 a'4 c''4 a'4 }
sop.2 = { f''1 }
alt.2 = { f'2 c''2 }
bas.2 = { f2 c'2 }

fl.3 = { g''4 b''4 d'''4 b''4 }
ob.3 = { g''2 d'''2 }
cl.3 = { d''4. b'8 g'2 }
sop.3 = { g''2 d'''2 }
alt.3 = { g'4 b'4 d''4 b'4 }
bas.3 = { g1 }

fl.4 = { c''2 g''2 }
ob.4 = { c''4 e''4 g''4 e''4 }
cl.4 = { c'4 e'4 g'4 e'4 }
sop.4 = { c''1 }
alt.4 = { c'2 g'2 }
bas.4 = { c2 g2 }

fl.5 = { a''4 c'''4 e'''4 c'''4 }
ob.5 = { a''2 e'''2 }
cl.5 = { e''4. c''8 a'2 }
sop.5 = { a''2 e'''2 }
alt.5 = { a'4 c''4 e''4 c''4 }
bas.5 = { a1 }

fl.6 = { d''2 a''2 }
ob.6 = { d''4 f''4 a''4 f''4 }
cl.6 = { d'4 f'4 a'4 f'4 }
sop.6 = { d''1 }
alt.6 = { d'2 a'2 }
bas.6 = { d2 a2 }

fl.7 = { g''4 b''4 d'''4 b''4 }
ob.7 = { g''2 d'''2 }
cl.7 = { d''4. b'8 g'2 }
sop.7 = { g''2 d'''2 }
alt.7 = { g'4 b'4 d''4 b'4 }
bas.7 = { g1 }

fl.8 = { c''2 g''2 }
ob.8 = { c''4 e''4 g''4 e''4 }
cl.8 = { c'4 e'4 g'4 e'4 }
sop.8 = { c''1 }
alt.8 = { c'2 g'2 }
bas.8 = { c2 g2 }

fl.9 = { f''4 a''4 c'''4 a''4 }
ob.9 = { f''2 c'''2 }
cl.9 = { c''4. a'8 f'2 }
sop.9 = { f''2 c'''2 }
alt.9 = { f'4 a'4 c''4 a'4 }
bas.9 = { f1 }

fl.10 = { g''1 }
ob.10 = { g''1 }
cl.10 = { g'1 }
sop.10 = { g''1 }
alt.10 = { g'1 }
bas.10 = { g1 }

fl = {
  \clef treble \key c \major \time 4/4
  \fl.1 | \fl.2 | \fl.3 | \fl.4 | \fl.5 | \fl.6 | \fl.7 | \fl.8 | \fl.9 | \fl.10 | \bar "|."
}
ob = {
  \clef treble \key c \major \time 4/4
  \ob.1 | \ob.2 | \ob.3 | \ob.4 | \ob.5 | \ob.6 | \ob.7 | \ob.8 | \ob.9 | \ob.10 | \bar "|."
}
cl = {
  \clef treble \key c \major \time 4/4
  \cl.1 | \cl.2 | \cl.3 | \cl.4 | \cl.5 | \cl.6 | \cl.7 | \cl.8 | \cl.9 | \cl.10 | \bar "|."
}
sop = {
  \clef treble \key c \major \time 4/4
  \sop.1 | \sop.2 | \sop.3 | \sop.4 | \sop.5 | \sop.6 | \sop.7 | \sop.8 | \sop.9 | \sop.10 | \bar "|."
}
alt = {
  \clef treble \key c \major \time 4/4
  \alt.1 | \alt.2 | \alt.3 | \alt.4 | \alt.5 | \alt.6 | \alt.7 | \alt.8 | \alt.9 | \alt.10 | \bar "|."
}
bas = {
  \clef bass \key c \major \time 4/4
  \bas.1 | \bas.2 | \bas.3 | \bas.4 | \bas.5 | \bas.6 | \bas.7 | \bas.8 | \bas.9 | \bas.10 | \bar "|."
}

\score {
  <<
    \new StaffGroup \with { instrumentName = "Winds" shortInstrumentName = "Wi." } <<
      \new Staff \with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } \fl
      \new Staff \with { instrumentName = "Oboe" shortInstrumentName = "Ob." midiInstrument = "oboe" } \ob
      \new Staff \with { instrumentName = "Clarinet" shortInstrumentName = "Cl." midiInstrument = "clarinet" } \cl
    >>
    \new ChoirStaff \with { instrumentName = "Choir" shortInstrumentName = "Ch." } <<
      \new Staff \with { instrumentName = "Soprano" shortInstrumentName = "S." midiInstrument = "choir aahs" } \sop
      \new Staff \with { instrumentName = "Alto" shortInstrumentName = "A." midiInstrument = "choir aahs" } \alt
      \new Staff \with { instrumentName = "Bass" shortInstrumentName = "B." midiInstrument = "choir aahs" } \bas
    >>
  >>
  \layout {}
  \midi {}
}
