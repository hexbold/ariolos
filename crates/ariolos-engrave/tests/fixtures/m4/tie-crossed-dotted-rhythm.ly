\version "2.26.0"
\language "english"

\header { title = "Ties Of Crossed Voices In A Dotted Rhythm" tagline = ##f }

% Crossed voices a second apart, both tied from a dotted note, or the first voice alone (bar 6).
% The first voice's tie curves down under its heads and starts after the dot that the second
% voice's note sets below its own.

% Two voices on one staff, the first (stems up) below the second: a second apart in bars 1, 3
% to 6, a third in bar 2. Bar 3: a dotted half tied over the bar line; bar 5: single notes.

up.1 = { bf'4.~ bf'8 bf'4.~ bf'8 }
lo.1 = { <c''~ e''>4. <c'' e''>8 <c''~ e''>4. <c'' e''>8 }

up.2 = { a'4.~ a'8 a'4.~ a'8 }
lo.2 = { <c''~ e''>4. <c'' e''>8 <c''~ e''>4. <c'' e''>8 }

up.3 = { bf'4 bf'2.~ }
lo.3 = { <c'' e''>4 <c''~ e''>2. }

up.4 = { bf'4 bf'2. }
lo.4 = { <c'' e''>4 <c'' e''>2. }

up.5 = { bf'2.~ bf'4 }
lo.5 = { c''2.~ c''4 }

up.6 = { bf'2.~ bf'4 }
lo.6 = { <c'' e''>2. <c'' e''>4 }

upPart = {
  \voiceOne \clef treble \key c \major \time 4/4
  \up.1 | \up.2 | \up.3 | \up.4 | \up.5 | \up.6 | \bar "|."
}
loPart = {
  \voiceTwo \clef treble \key c \major \time 4/4
  \lo.1 | \lo.2 | \lo.3 | \lo.4 | \lo.5 | \lo.6 | \bar "|."
}

\score {
  \new Staff \with { instrumentName = "Oboes" midiInstrument = "oboe" } <<
    \new Voice = "upPart" \upPart
    \new Voice = "loPart" \loPart
  >>
  \layout {}
  \midi {}
}
