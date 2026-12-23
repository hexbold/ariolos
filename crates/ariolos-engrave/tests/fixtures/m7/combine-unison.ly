\version "2.26.0"
\language "english"

\header { title = "Combine Unison" tagline = ##f }

% Two flutes in unison with equal slurs, dynamics and staccatos (a2), apart in thirds for a bar, then a2 again; an oboe below stays alone.

fla.1 = { g''4\f( a''4 b''4 g''4) }
flb.1 = { g''4\f( a''4 b''4 g''4) }
ob.1 = { d''1\f }

fla.2 = { c'''4-. b''4-. a''4-. g''4-. }
flb.2 = { c'''4-. b''4-. a''4-. g''4-. }
ob.2 = { e''2 d''2 }

fla.3 = { a''2 fs''2 }
flb.3 = { fs''2 d''2 }
ob.3 = { d''1 }

fla.4 = { g''1\fermata }
flb.4 = { g''1\fermata }
ob.4 = { b'1\fermata }

fluteOne = {
  \clef treble \key g \major \time 4/4
  \fla.1 | \fla.2 | \fla.3 | \fla.4 | \bar "|."
}
fluteTwo = {
  \clef treble \key g \major \time 4/4
  \flb.1 | \flb.2 | \flb.3 | \flb.4 | \bar "|."
}
oboe = {
  \clef treble \key g \major \time 4/4
  \ob.1 | \ob.2 | \ob.3 | \ob.4 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Flute 1" shortInstrumentName = "Fl. 1" midiInstrument = "flute" } \fluteOne
    \new Staff \with { instrumentName = "Flute 2" shortInstrumentName = "Fl. 2" midiInstrument = "flute" } \fluteTwo
    \new Staff \with { instrumentName = "Oboe" shortInstrumentName = "Ob." midiInstrument = "oboe" } \oboe
  >>
  \layout {}
  \midi {}
}
