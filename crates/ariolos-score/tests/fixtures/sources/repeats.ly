\version "2.24.0"
\language "english"
\header { tagline = ##f }

% A bare duration repeats the preceding note or chord in the bar; a pitched rest is neither.
rh.one = { c'4 <d' f'>4-. r4 4 }
lh.one = { c4 d4\rest 4 4 }
dr.one = \drummode { <bd sn>4 4 hh4 4 }

% Nothing to repeat in the bar: text-only.
rh.two = { 2 <e' g'>4 q4 }
lh.two = { <c e>4 q4 4 4 }
dr.two = \drummode { 4 sn4 8 8 4 }

\score {
  <<
    \new Staff { \time 4/4 \rh.one \rh.two }
    \new Staff { \clef bass \lh.one \lh.two }
    \new DrumStaff { \dr.one \dr.two }
  >>
  \layout { }
  \midi { }
}
