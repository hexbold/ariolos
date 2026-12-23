\version "2.26.0"
\language "english"

\header { title = "No Lone Last Bar" tagline = ##f }

% Nine equal bars of which four fit a line and five do not: the last line is not left to one
% short bar under two full lines (4 + 4 + 1); the lines share the bars (3 + 4 + 2).

melody.1 = { g'4 a'4 b'4 a'4 }
guitar.1 = { g,4 <d g b>4 d4 <d g b>4 }

melody.2 = { g'4 a'4 b'4 a'4 }
guitar.2 = { g,4 <d g b>4 d4 <d g b>4 }

melody.3 = { g'4 a'4 b'4 a'4 }
guitar.3 = { g,4 <d g b>4 d4 <d g b>4 }

melody.4 = { g'4 a'4 b'4 a'4 }
guitar.4 = { g,4 <d g b>4 d4 <d g b>4 }

melody.5 = { g'4 a'4 b'4 a'4 }
guitar.5 = { g,4 <d g b>4 d4 <d g b>4 }

melody.6 = { g'4 a'4 b'4 a'4 }
guitar.6 = { g,4 <d g b>4 d4 <d g b>4 }

melody.7 = { g'4 a'4 b'4 a'4 }
guitar.7 = { g,4 <d g b>4 d4 <d g b>4 }

melody.8 = { g'4 a'4 b'4 a'4 }
guitar.8 = { g,4 <d g b>4 d4 <d g b>4 }

melody.9 = { g'4 a'4 b'4 a'4 }
guitar.9 = { g,4 <d g b>4 d4 <d g b>4 }

verseWords = \lyricmode { climb -- ing roll -- ing climb -- ing roll -- ing climb -- ing roll -- ing climb -- ing roll -- ing climb -- ing roll -- ing climb -- ing roll -- ing climb -- ing roll -- ing climb -- ing roll -- ing climb -- ing roll -- ing }
melodyVoice = { \clef treble \key g \major \time 4/4 \tempo 4 = 96 \melody.1 | \melody.2 | \melody.3 | \melody.4 | \melody.5 | \melody.6 | \melody.7 | \melody.8 | \melody.9 | \bar "|." }
guitarPart = { \clef "treble_8" \key g \major \time 4/4 \guitar.1 | \guitar.2 | \guitar.3 | \guitar.4 | \guitar.5 | \guitar.6 | \guitar.7 | \guitar.8 | \guitar.9 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Voice" shortInstrumentName = "V." midiInstrument = "choir aahs" } { \new Voice = "mel" \melodyVoice }
    \new Lyrics \lyricsto "mel" \verseWords
    \new Staff \with { instrumentName = "Guitar" shortInstrumentName = "Gtr." midiInstrument = "acoustic guitar (nylon)" } { \guitarPart }
  >>
  \layout {}
  \midi {}
}
