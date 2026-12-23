\version "2.26.0"
\language "english"
\header { title = "Fixed rest positions" tagline = ##f }

mel.1 = { b'1\rest }
mel.2 = { a'2\rest a''2\rest }
mel.3 = { b'4\rest \clef bass b'4\rest \clef treble b'4\rest c''4 }
mel.4 = { << { b'4\rest b'2.\rest } \\ { b'4 c'2. } >> }
mel.5 = { << { b'2\rest a'2\rest } \\ { b'2\rest r2 } >> }
mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \bar "|."
}
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }
