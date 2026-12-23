\version "2.26.0"
\language "english"

\header {
  title = "Andante"
  subtitle = "for string quartet"
  composer = "Ariolos example"
  tagline = ##f
}

violinOne.1 = { a'4.\p( d''8 d''2) }
violinTwo.1 = { r8 f'8-.\p f'8-. f'8-. r8 d'8-. d'8-. d'8-. }
violaPart.1 = { a1\p }
celloPart.1 = { d2\p f2 }

violinOne.2 = { bf'4.( d''8 cs''2) }
violinTwo.2 = { r8 g'8-. g'8-. g'8-. r8 e'8-. e'8-. e'8-. }
violaPart.2 = { d'2( a2) }
celloPart.2 = { g2 a2 }

violinOne.3 = { d''4\<( f''4 d''4 c''4) }
violinTwo.3 = { r8 f'8-. f'8-. f'8-. r8 f'8-. f'8-. f'8-. }
violaPart.3 = { a2\<( bf2) }
celloPart.3 = { d2\< bf,2 }

violinOne.4 = { bf'4\mf\>( c''8 bf'8 a'2)\! }
violinTwo.4 = { r8 g'8-. g'8-. g'8-. e'2 }
violaPart.4 = { d'2\mf\>( cs'2)\! }
celloPart.4 = { g,2\mf\> a,2\! }

violinOne.5 = { c''1\p }
violinTwo.5 = { a'4( bf'4 a'2) }
violaPart.5 = { c'4.\mf^"espress."( f'8 f'2) }
celloPart.5 = { f,4-.\p r4 c4-. r4 }

violinOne.6 = { f''2( c''2) }
violinTwo.6 = { bf'4( a'4 g'2) }
violaPart.6 = { d'4.( f'8 e'2) }
celloPart.6 = { bf,4-. r4 c4-. r4 }

violinOne.7 = { c''2( d''2 }
violinTwo.7 = { a'1 }
violaPart.7 = { f'4( a'4 f'4 e'4) }
celloPart.7 = { f4-. r4 d4-. r4 }

violinOne.8 = { bf'2\< a'2) }
violinTwo.8 = { g'2\< e'2 }
violaPart.8 = { d'4\<( e'8 d'8 cs'2) }
celloPart.8 = { g,4-.\< r4 a,2 }

violinOne.9 = { a'4.\f( d''8 d''2) }
violinTwo.9 = { r8 f'8--\f f'8-- f'8-- r8 g'8-- g'8-- g'8-- }
violaPart.9 = { d'1\f~ }
celloPart.9 = { d2\f bf,2 }

violinOne.10 = { f''2->( e''4. d''8) }
violinTwo.10 = { r8 a'8-- a'8-- a'8-- r8 g'8-- g'8-- g'8-- }
violaPart.10 = { d'2 cs'2 }
celloPart.10 = { a,1 }

violinOne.11 = { d''4\mp( f''4 d''4 bf'4) }
violinTwo.11 = { f'1\mp }
violaPart.11 = { d'1\mp }
celloPart.11 = { bf,1\mp }

violinOne.12 = { bf'4.\>( a'8 a'2) }
violinTwo.12 = { g'2\>( e'2) }
violaPart.12 = { e'2\>( cs'2) }
celloPart.12 = { g,2\> a,2 }

violinOne.13 = { a'4.\p( d''8 d''2) }
violinTwo.13 = { r8 f'8-.\p f'8-. f'8-. r8 f'8-. f'8-. f'8-. }
violaPart.13 = { d'2\p( a2) }
celloPart.13 = { d1\p~ }

violinOne.14 = { bf'4.( d''8 cs''2) }
violinTwo.14 = { r8 g'8-. g'8-. g'8-. r8 e'8-. e'8-. e'8-. }
violaPart.14 = { bf2( a2) }
celloPart.14 = { d1~ }

violinOne.15 = { d''2\>( bf'2 }
violinTwo.15 = { f'2\> g'2 }
violaPart.15 = { d'1\> }
celloPart.15 = { d1\>~ }

violinOne.16 = { a'1\pp\fermata) }
violinTwo.16 = { f'1\pp\fermata }
violaPart.16 = { a1\pp\fermata }
celloPart.16 = { d1\pp\fermata }

violinOne = {
  \clef treble \key d \minor \time 4/4 \tempo "Andante" 4 = 72
  \violinOne.1 | \violinOne.2 | \violinOne.3 | \violinOne.4 | \violinOne.5 | \violinOne.6 | \violinOne.7 | \violinOne.8 |
  \violinOne.9 | \violinOne.10 | \violinOne.11 | \violinOne.12 | \violinOne.13 | \violinOne.14 | \violinOne.15 | \violinOne.16 | \bar "|."
}

violinTwo = {
  \clef treble \key d \minor \time 4/4
  \violinTwo.1 | \violinTwo.2 | \violinTwo.3 | \violinTwo.4 | \violinTwo.5 | \violinTwo.6 | \violinTwo.7 | \violinTwo.8 |
  \violinTwo.9 | \violinTwo.10 | \violinTwo.11 | \violinTwo.12 | \violinTwo.13 | \violinTwo.14 | \violinTwo.15 | \violinTwo.16 | \bar "|."
}

violaPart = {
  \clef alto \key d \minor \time 4/4
  \violaPart.1 | \violaPart.2 | \violaPart.3 | \violaPart.4 | \violaPart.5 | \violaPart.6 | \violaPart.7 | \violaPart.8 |
  \violaPart.9 | \violaPart.10 | \violaPart.11 | \violaPart.12 | \violaPart.13 | \violaPart.14 | \violaPart.15 | \violaPart.16 | \bar "|."
}

celloPart = {
  \clef bass \key d \minor \time 4/4
  \celloPart.1 | \celloPart.2 | \celloPart.3 | \celloPart.4 | \celloPart.5 | \celloPart.6 | \celloPart.7 | \celloPart.8 |
  \celloPart.9 | \celloPart.10 | \celloPart.11 | \celloPart.12 | \celloPart.13 | \celloPart.14 | \celloPart.15 | \celloPart.16 | \bar "|."
}

\score {
  \new StaffGroup <<
    \new Staff \with { instrumentName = "Violin I" shortInstrumentName = "Vln. I" midiInstrument = "violin" } \violinOne
    \new Staff \with { instrumentName = "Violin II" shortInstrumentName = "Vln. II" midiInstrument = "violin" } \violinTwo
    \new Staff \with { instrumentName = "Viola" shortInstrumentName = "Vla." midiInstrument = "viola" } \violaPart
    \new Staff \with { instrumentName = "Cello" shortInstrumentName = "Vc." midiInstrument = "cello" } \celloPart
  >>
  \layout {}
  \midi {}
}
