\version "2.24.0"
\language "english"
% Voice, violin, cello and piano with pedal: hairpins on held notes, a repeat with two
% endings, rit., a tempo and a fermata.
\score {
  <<
    \new Staff \with { instrumentName = "Voice" midiInstrument = "choir aahs" } {
      \tempo 4 = 72
      \repeat volta 2 { c''1\p\< | d''2\mf e''2 | } \alternative { { f''1\> | } { g''1\f | } }
      a''2^"rit." g''2 | f''1\>~ | f''2\p^"a tempo" e''2 | c''1\fermata |
    }
    \new Staff \with { instrumentName = "Violin" midiInstrument = "violin" } {
      \repeat volta 2 { e'1\p\<~ | e'2\mf g'4-. a'4-> | } \alternative { { a'1 | } { b'1\f | } }
      c''4( b'4 a'4 g'4) | a'1\>~ | a'2\p g'2 | e'1\fermata |
    }
    \new Staff \with { instrumentName = "Cello" midiInstrument = "cello" } {
      \clef bass
      \repeat volta 2 { c1\p\< | g,2\mf c2 | } \alternative { { f,1 | } { g,1\f | } }
      f2 e2 | d1\> | g,2\p g,2 | c1\fermata |
    }
    \new PianoStaff \with { instrumentName = "Piano" } <<
      \new Staff = "up" {
        \repeat volta 2 { <e' g'>2\p <e' g'>2 | <d' g'>2 <e' g'>2 | }
        \alternative { { <f' a'>1 | } { <d' g'>1\f | } }
        <f' a'>2 <e' g'>2 | <d' f'>1 | <d' f'>2\p <b d'>2 | <c' e'>1\fermata |
      }
      \new Staff = "down" <<
        \new Voice = "leftHand" {
          \clef bass
          \repeat volta 2 { c2 g2 | b,2 c2 | } \alternative { { f1 | } { g1 | } }
          f2 c2 | d1 | g,2 g,2 | c1\fermata |
        }
        \new Voice = "pedalControl" {
          \repeat volta 2 { s1\sustainOn | s2\sustainOff\sustainOn s2\sustainOff | }
          \alternative { { s1 | } { s1 | } }
          s1\sustainOn | s1\sustainOff\sustainOn | s1\sustainOff | s1 |
        }
      >>
    >>
  >>
  \layout { }
  \midi { }
}
