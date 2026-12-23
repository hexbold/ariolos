\version "2.24.0"
\header { title = "Generic" }
global = { \key g \major \time 3/4 }
melody = \relative c'' {
  \partial 4 d4 |
  \repeat volta 2 { g4 fis8( e) d4 | \grace { c16 } b2 a4~ | }
  \alternative { { a2 d4 | } { a2. | } }
  \bar "||"
  \time 2/4
  << { b4 c | d2~ | d4 c } \\ { g,2 | \tuplet 3/2 { a8 b c } d4 | g,4 a } >> |
  \key d \major
  r8 fis e d | cis2 \bar "|."
}
bassline = \relative c {
  \clef bass
  r4 |
  \repeat volta 2 { g2. | d'2 c4 | }
  \alternative { { d2. | } { d,2. | } }
  \time 2/4
  g2 | fis | e4 d | \key d \major a'2 | d,2
}
\score {
  \new PianoStaff <<
    \new Staff { \global \melody }
    \new Staff { \global \bassline }
  >>
  \layout { }
  \midi { }
}
