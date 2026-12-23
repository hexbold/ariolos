\version "2.26.0"
\language "english"

\header { title = "Scripts" tagline = ##f }

% Every script the Ariolos engraver draws (the ornaments of wave E1a are in scripts-new.ly), on its own side over stems down, then forced below under stems up.
mel.1 = { c''4-> c''4\coda c''4\downbow c''4\espressivo }
mel.2 = { c''4\fermata c''4\flageolet c''4\longfermata c''4-^ }
mel.3 = { c''4\mordent c''4-_ c''4\prall r4 }
mel.4 = { c''4\reverseturn c''4\segno c''4\shortfermata c''4\snappizzicato }
mel.5 = { c''4-! c''4-. c''4-+ c''4-- }
mel.6 = { c''4\thumb c''4\trill c''4\turn c''4\upbow }
mel.7 = { c''4\verylongfermata r4 r4 r4 }
mel.8 = { a'4_> a'4_\coda a'4_\downbow a'4_\espressivo }
mel.9 = { a'4_\fermata a'4_\flageolet a'4_\longfermata a'4_^ }
mel.10 = { a'4_\mordent a'4__ a'4_\prall r4 }
mel.11 = { a'4_\reverseturn a'4_\segno a'4_\shortfermata a'4_\snappizzicato }
mel.12 = { a'4_! a'4_. a'4_+ a'4_- }
mel.13 = { a'4_\thumb a'4_\trill a'4_\turn a'4_\upbow }
mel.14 = { a'4_\verylongfermata r4 r4 r4 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \mel.9 | \mel.10 | \mel.11 | \mel.12 | \mel.13 | \mel.14 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
