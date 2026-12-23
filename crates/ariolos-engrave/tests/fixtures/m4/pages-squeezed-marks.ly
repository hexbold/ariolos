\version "2.26.0"
\language "english"

\header { title = "Marks Between Squeezed Staves" tagline = ##f }

% Eight systems of four staves, the violins in a group. Violin 1 has dots, dynamics and a
% hairpin under low notes, violin 2 accents over high notes: their marks stand in one gap.
% On a page that holds its systems only with the staves closer, the staves move together no
% further than these marks, the ink and LilyPond's minimum distances allow, and nothing
% leaves the page.

fl.1 = { g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 }
va.1 = { d'4-. d'4-. d'2\f }
vb.1 = { g''4-> g''4-> g''2-> }
vc.1 = { c2-> g2 }

fl.2 = { g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 }
va.2 = { d'4\p\< e'4 f'4 g'4\! }
vb.2 = { g''4 a''4-> g''4-> a''4 }
vc.2 = { c4 e4 g2-> }

fl.3 = { g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 }
va.3 = { d'4-. d'4-. d'2\f }
vb.3 = { g''4-> g''4-> g''2-> }
vc.3 = { c2-> g2 }

fl.4 = { g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 }
va.4 = { d'4\p\< e'4 f'4 g'4\! }
vb.4 = { g''4 a''4-> g''4-> a''4 }
vc.4 = { c4 e4 g2-> }

fl.5 = { g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 }
va.5 = { d'4-. d'4-. d'2\f }
vb.5 = { g''4-> g''4-> g''2-> }
vc.5 = { c2-> g2 }

fl.6 = { g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 }
va.6 = { d'4\p\< e'4 f'4 g'4\! }
vb.6 = { g''4 a''4-> g''4-> a''4 }
vc.6 = { c4 e4 g2-> }

fl.7 = { g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 }
va.7 = { d'4-. d'4-. d'2\f }
vb.7 = { g''4-> g''4-> g''2-> }
vc.7 = { c2-> g2 }

fl.8 = { g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 }
va.8 = { d'4\p\< e'4 f'4 g'4\! }
vb.8 = { g''4 a''4-> g''4-> a''4 }
vc.8 = { c4 e4 g2-> }

fl.9 = { g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 }
va.9 = { d'4-. d'4-. d'2\f }
vb.9 = { g''4-> g''4-> g''2-> }
vc.9 = { c2-> g2 }

fl.10 = { g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 }
va.10 = { d'4\p\< e'4 f'4 g'4\! }
vb.10 = { g''4 a''4-> g''4-> a''4 }
vc.10 = { c4 e4 g2-> }

fl.11 = { g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 }
va.11 = { d'4-. d'4-. d'2\f }
vb.11 = { g''4-> g''4-> g''2-> }
vc.11 = { c2-> g2 }

fl.12 = { g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 }
va.12 = { d'4\p\< e'4 f'4 g'4\! }
vb.12 = { g''4 a''4-> g''4-> a''4 }
vc.12 = { c4 e4 g2-> }

fl.13 = { g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 }
va.13 = { d'4-. d'4-. d'2\f }
vb.13 = { g''4-> g''4-> g''2-> }
vc.13 = { c2-> g2 }

fl.14 = { g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 }
va.14 = { d'4\p\< e'4 f'4 g'4\! }
vb.14 = { g''4 a''4-> g''4-> a''4 }
vc.14 = { c4 e4 g2-> }

fl.15 = { g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 }
va.15 = { d'4-. d'4-. d'2\f }
vb.15 = { g''4-> g''4-> g''2-> }
vc.15 = { c2-> g2 }

fl.16 = { g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 g''16 a''16 b''16 a''16 }
va.16 = { d'4\p\< e'4 f'4 g'4\! }
vb.16 = { g''4 a''4-> g''4-> a''4 }
vc.16 = { c4 e4 g2-> }

flute = { \clef treble \key c \major \time 4/4 \fl.1 | \fl.2 | \fl.3 | \fl.4 | \fl.5 | \fl.6 | \fl.7 | \fl.8 | \fl.9 | \fl.10 | \fl.11 | \fl.12 | \fl.13 | \fl.14 | \fl.15 | \fl.16 | \bar "|." }
violinOne = { \clef treble \key c \major \time 4/4 \va.1 | \va.2 | \va.3 | \va.4 | \va.5 | \va.6 | \va.7 | \va.8 | \va.9 | \va.10 | \va.11 | \va.12 | \va.13 | \va.14 | \va.15 | \va.16 | \bar "|." }
violinTwo = { \clef treble \key c \major \time 4/4 \vb.1 | \vb.2 | \vb.3 | \vb.4 | \vb.5 | \vb.6 | \vb.7 | \vb.8 | \vb.9 | \vb.10 | \vb.11 | \vb.12 | \vb.13 | \vb.14 | \vb.15 | \vb.16 | \bar "|." }
cello = { \clef bass \key c \major \time 4/4 \vc.1 | \vc.2 | \vc.3 | \vc.4 | \vc.5 | \vc.6 | \vc.7 | \vc.8 | \vc.9 | \vc.10 | \vc.11 | \vc.12 | \vc.13 | \vc.14 | \vc.15 | \vc.16 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \flute
    \new StaffGroup <<
      \new Staff \with { instrumentName = "Violin 1" midiInstrument = "violin" } \violinOne
      \new Staff \with { instrumentName = "Violin 2" midiInstrument = "violin" } \violinTwo
    >>
    \new Staff \with { instrumentName = "Cello" midiInstrument = "cello" } \cello
  >>
  \layout {}
  \midi {}
}
