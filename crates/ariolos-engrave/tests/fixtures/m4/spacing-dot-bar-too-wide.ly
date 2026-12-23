\version "2.26.0"
\language "english"

\header { title = "A Bar Too Wide For Its Dots" tagline = ##f }

% Bars of dotted sixteenths with signs on every note, each about as wide as a line at a large
% staff size. Where a bar alone is wider than its line with the white a dot keeps before the
% next sign, the dots give that white up, down to the ink's least distance, and the bar stays
% inside its line.

vn.1 = { cs''16. d''32 fs''16. a''32 b''16. e''32 e''16. b''32 a''16. fs''32 d''16. cs''32 g''16. gs''32 c''16. ds''32 f''16. as''32 as''16. f''32 ds''16. c''32 gs''16. g''32 }
vc.1 = { cs8. d16 fs8. a16 b8. e16 e8. b16 a8. fs16 d8. cs16 }

vn.2 = { d''16. ds''32 g''16. as''32 c''16. f''32 f''16. c''32 as''16. g''32 ds''16. d''32 gs''16. a''32 cs''16. e''32 fs''16. b''32 b''16. fs''32 e''16. cs''32 a''16. gs''32 }
vc.2 = { d8. ds16 g8. as16 c8. f16 f8. c16 as8. g16 ds8. d16 }

vn.3 = { ds''16. e''32 gs''16. b''32 cs''16. fs''32 fs''16. cs''32 b''16. gs''32 e''16. ds''32 a''16. as''32 d''16. f''32 g''16. c''32 c''16. g''32 f''16. d''32 as''16. a''32 }
vc.3 = { ds8. e16 gs8. b16 cs8. fs16 fs8. cs16 b8. gs16 e8. ds16 }

violin = { \clef treble \key c \major \time 12/8 \vn.1 | \vn.2 | \vn.3 | \bar "|." }
cello = { \clef bass \key c \major \time 12/8 \vc.1 | \vc.2 | \vc.3 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Violin" midiInstrument = "violin" } \violin
    \new Staff \with { instrumentName = "Cello" midiInstrument = "cello" } \cello
  >>
  \layout {}
  \midi {}
}
