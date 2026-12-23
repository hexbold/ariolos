\version "2.26.0"
\language "english"
\header {
  title = "Night Ferry"
  subtitle = "Barcarolle"
  tagline = ##f
}

upper.1 = { f'8-1\p( bf'8 d''8 f''4-5 ef''8 }
lower.1 = { bf,8 f8 bf8 <d' f'>4 bf8 }

upper.2 = { d''4. c''8 bf'8 g'8) }
lower.2 = { g,8 d8 g8 <bf d'>4 g8 }

upper.3 = { g'8\<( bf'8 c''8 <g' d''>4 <a' ef''>8 }
lower.3 = { ef8 g8 bf8 c8 g8 bf8 }

upper.4 = { <bf' f''>4.\mf <a' c''>4)\> r8\! }
lower.4 = { f,8 c8 a8 f8 a8 ef'8 }

upper.5 = { d''4\mp( c''8 bf'8 d''8 g''8 }
lower.5 = { g,8 d8 g8 <bf d'>4 g8 }

upper.6 = { f''4. d''4 c''8) }
lower.6 = { d8 f8 bf8 <d' f'>4 bf8 }

upper.7 = { bf'8\>( a'8 g'8 a'4 c''8 }
lower.7 = { ef8 g8 bf8 f,8 c8 a8 }

upper.8 = { <d' f' bf'>4.\p) r4 f'8 }
lower.8 = { bf,8 f8 bf8 <d' f'>4. }

upper.9 = { g'8\mp( c''8 ef''8 g''4 f''8 }
lower.9 = { c8 g8 c'8 <ef' g'>4 c'8 }

upper.10 = { ef''4. d''8 c''8 a'8) }
lower.10 = { a,8 ef8 a8 <c' ef'>4 a8 }

upper.11 = { bf'8\<( d''8 f''8 a''4 g''8 }
lower.11 = { bf,8 f8 bf8 d8 f8 bf8 }

upper.12 = { <bf' f''>4.\f <a' ef''>4.) }
lower.12 = { f,8 c8 a8 f8 a8 c'8 }

upper.13 = { <bf' d''>4\>( c''8 bf'8 g'8 ef'8 }
lower.13 = { ef8 g8 bf8 <g bf>4 ef8 }

upper.14 = { <d' f'>4.\mp bf'4 d''8) }
lower.14 = { d8 f8 bf8 <f bf>4 d8 }

upper.15 = { c''8^"rit."( bf'8 g'8 a'4\> f'8 }
lower.15 = { ef8 g8 bf8 f,8 c8 a8 }

upper.16 = { <d' f' bf'>2.\pp)\fermata }
lower.16 = { <bf, f bf>2.\fermata }

upper = {
  \clef treble \key bf \major \time 6/8 \tempo "Andantino" 4. = 54
  \upper.1 | \upper.2 | \upper.3 | \upper.4 | \upper.5 | \upper.6 | \upper.7 | \upper.8 |
  \upper.9 | \upper.10 | \upper.11 | \upper.12 | \upper.13 | \upper.14 | \upper.15 | \upper.16 | \bar "|."
}
lower = {
  \clef bass \key bf \major \time 6/8
  \lower.1 | \lower.2 | \lower.3 | \lower.4 | \lower.5 | \lower.6 | \lower.7 | \lower.8 |
  \lower.9 | \lower.10 | \lower.11 | \lower.12 | \lower.13 | \lower.14 | \lower.15 | \lower.16 | \bar "|."
}

\score {
  \new PianoStaff \with { instrumentName = "Piano" midiInstrument = "acoustic grand" } <<
    \new Staff \upper
    \new Staff \lower
  >>
  \layout {}
  \midi {}
}
