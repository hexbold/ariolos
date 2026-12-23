\version "2.26.0"
\language "english"

\header { title = "Drums" tagline = ##f }

dr.1 = \drummode { bd4 sn4 <bd hh>8 hh8 sn4 }
dr.2 = \drummode { << { hh8 hh8 hh8 hh8 hh8 hh8 hh8 hh8 } \\ { bd4 sn4 bd4 sn4 } >> }
dr.3 = \drummode { cymc4 tomh8 tommh8 tomml8 tomfh8 toml4 }
dr.4 = \drummode { hhho4 hhc4 ss4 cb4 }
dr.5 = \drummode { tamb4 cymr4 cyms4 wbh4 }

drumsPart = { \time 4/4 \dr.1 | \dr.2 | \dr.3 | \dr.4 | \dr.5 | \bar "|." }

\score {
  \new DrumStaff \with { instrumentName = "Drums" shortInstrumentName = "Dr." } \drumsPart
  \layout {}
  \midi {}
}
