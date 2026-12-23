\version "2.26.0"
\language "english"

\header {
  title = "Drums"
  tagline = ##f
}

% backbeat groove
drumsPart.1 = \drummode { bd4 sn4 bd4 sn4 }

% pushed kick
drumsPart.2 = \drummode { bd8 bd8 sn4 bd4 sn4 }

% hats alone
drumsPart.3 = \drummode { hh4 hh4 hh4 hh4 }

% final hit
drumsPart.4 = \drummode { bd1 }

drumsPart = { \time 4/4 \drumsPart.1 | \drumsPart.2 | \drumsPart.3 | \drumsPart.4 | }

\score {
  \new DrumStaff \drumsPart
  \layout {}
  \midi {}
}
