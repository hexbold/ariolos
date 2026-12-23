\version "2.26.0"
\language "english"
\header { title = "Lyrics unfold" tagline = ##f }
mel = { \repeat unfold 2 { c''4 d'' e''2 | } f''1 | }
\score {
  <<
    \new Voice = "v" \mel
    \new Lyrics \lyricsto "v" { a b c d e f g }
  >>
  \layout { }
  \midi { }
}
