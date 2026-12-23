\version "2.24.0"
\language "english"
\header { tagline = ##f }
% === BAR 1 === C major: I
up.1 = { c''4-. d''8( e'') <c'' e''>4\p\< \tuplet 3/2 { f''8 g'' a'' } }
lo.1 = { c4 e g c'\! }
% === BAR 2 ===
up.2 = { \acciaccatura d''8 c''2~ c''4 r4 }
lo.2 = { << { e'2 f'2 } \\ { c'1 } >> }

upper = { \clef treble \key c \major \time 4/4 \up.1 | \up.2 | \bar "|.}" }
lower = { \clef bass \key c \major \time 4/4 \lo.1 | \lo.2 | }

\score {
  \new PianoStaff \with { instrumentName = "Piano" } <<
    \new Staff = "upper" \upper
    \new Staff = "lower" \lower
  >>
  \layout { }
  \midi { }
}
