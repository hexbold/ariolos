% expect: meaning.notation
\version "2.26.0"
\language "english"
\header { tagline = ##f }
beat.1 = \drummode { hh1 }
beat = { \clef percussion \time 4/4 \ottava #1 \beat.1 | }
\score { \new DrumStaff \beat \layout {} \midi {} }
