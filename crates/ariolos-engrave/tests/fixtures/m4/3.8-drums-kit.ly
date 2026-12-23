\version "2.26.0"
\language "english"

\header { title = "Drum Kit" tagline = ##f }

% Every drum-set instrument once (drums, hi-hat states, cymbals), drum chords of mixed heads,
% half and whole notes of crossed and circled heads, a roll, a flam, an accent and a tie.

dr.1 = \drummode { bda4 bd4 tomfl4 tomfh4 }
dr.2 = \drummode { toml4 sn4 sna4 sne4 }
dr.3 = \drummode { tomml4 tommh4 tomh4 ss4 }
dr.4 = \drummode { hh8 hhc8 hho8 hhho8 hhp4 hhs4 }
dr.5 = \drummode { cymr4 rb4 cymrb4 cymc4 }
dr.6 = \drummode { cyms4 cymcb4 cymch4 hc4 }
dr.7 = \drummode { <bd cymc>2 <sn cymch>2 }
dr.8 = \drummode { <hhp cyms>2 <bd rb>2 }
dr.9 = \drummode { cymr1 }
dr.10 = \drummode { sn4:32 \acciaccatura { sn8 } sn4 sn8-> sn8 <sn hh>4 }
dr.11 = \drummode { cymc2~ cymc2 }

drumsPart = {
  \time 4/4
  \dr.1 | \dr.2 | \dr.3 | \dr.4 | \dr.5 | \dr.6 | \dr.7 | \dr.8 | \dr.9 | \dr.10 | \dr.11 | \bar "|."
}

\score {
  \new DrumStaff \with { instrumentName = "Drums" shortInstrumentName = "Dr." } \drumsPart
  \layout {}
  \midi {}
}
