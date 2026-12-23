\version "2.26.0"
\language "english"

\header { title = "Combine Marks" tagline = ##f }

% Two bassoons: hairpins in two voices that close in a2 (the hidden end still closes the second hairpin), a fermata on the first player's rest while the second rests the bar, a dynamic on a rest (two voices), a text, a2 with fermatas.

bna.1 = { c4\p\< d4 e4 f4 }
bnb.1 = { a,4\p\< b,4 c4 d4 }

bna.2 = { g1\! }
bnb.2 = { g1\! }

bna.3 = { e2 r2\fermata }
bnb.3 = { R1 }

bna.4 = { R1 }
bnb.4 = { c4-> r4 r2 }

bna.5 = { r2\mf c2 }
bnb.5 = { e2\mf c2 }

bna.6 = { c1^"dolce" }
bnb.6 = { R1 }

bna.7 = { c1\fermata }
bnb.7 = { c1\fermata }

bassoonOne = {
  \clef bass \key c \major \time 4/4
  \bna.1 | \bna.2 | \bna.3 | \bna.4 | \bna.5 | \bna.6 | \bna.7 | \bar "|."
}
bassoonTwo = {
  \clef bass \key c \major \time 4/4
  \bnb.1 | \bnb.2 | \bnb.3 | \bnb.4 | \bnb.5 | \bnb.6 | \bnb.7 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Bassoon 1" shortInstrumentName = "Bn. 1" midiInstrument = "bassoon" } \bassoonOne
    \new Staff \with { instrumentName = "Bassoon 2" shortInstrumentName = "Bn. 2" midiInstrument = "bassoon" } \bassoonTwo
  >>
  \layout {}
  \midi {}
}
