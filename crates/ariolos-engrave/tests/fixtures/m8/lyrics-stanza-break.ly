\version "2.26.0"
\language "english"
\header { title = "Verse labels at system starts" tagline = ##f }

mel.1 = { c'4 e'4 g'4 e'4 }
mel.2 = { c'4 e'4 g'4 c''4 }
mel.3 = { c'4 e'4 g'4 e'4 }
mel.4 = { c'4 e'4 g'4 c''4 }
mel.5 = { c'4 e'4 g'4 e'4 }
mel.6 = { c'4 e'4 g'4 c''4 }
mel.7 = { c'4 e'4 g'4 e'4 }
mel.8 = { c'4 e'4 g'4 c''4 }
% Labels at each bar ensure that natural line breaks exercise labels at system starts.
verseOne = \lyricmode {
  \set stanza = "1." Morning voices singing clearly
  \set Lyrics.stanza = "10." Evening voices singing softly
  \set stanza = "1." Morning voices singing clearly
  \set Lyrics.stanza = "10." Evening voices singing softly
  \set stanza = "1." Morning voices singing clearly
  \set Lyrics.stanza = "10." Evening voices singing softly
  \set stanza = "1." Morning voices singing clearly
  \set Lyrics.stanza = "10." Evening voices singing softly
}
melody = { \clef treble \key df \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \bar "|." }
\score {
  <<
    \new Staff \with { instrumentName = "Soprano" shortInstrumentName = "S." midiInstrument = "choir aahs" } << \new Voice = "melody" \melody >>
    \new Lyrics \lyricsto "melody" \verseOne
  >>
  \layout {}
  \midi {}
}
