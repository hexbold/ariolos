\version "2.24.3"
\language "english"
\header {
  title = "Rich test"
  tagline = ##f
}
% COMPOSITION NOTES: fixture for the Rust printer, not a piece
%{ a block comment before the next bar %}

% === BAR 1 ===
vn.1 = { \tempo "Andante" 4 = 72 \clef treble \key d \minor \time 3/4 \partial 4 d''4\mf-> |
         e''8.[( f''16)] g''4^"dolce" a''4_\markup { \italic dolce } }
cb.1 = { \clef bass d,2.:32 r4 }
dr.1 = \drummode { bd4 sn8 hh16 hh toms4 }
% === BAR 2 ===
vn.2 = { \ottava #1 <a'' cs'''>2\fermata r4 \ottava #0 R2. s4 }
cb.2 = { << { a,4 b, c } \\ { d,2 r4 } >> } % trailing words
dr.2 = \drummode { bd4 bd bd }
% === BAR 3 ===
vn.3 = { \tuplet 3/2 4 { d''8 e'' f'' } \tuplet 5/4 { g''16 a'' b'' c''' d''' } \grace { c''16 d'' } e''2.-3 \bar "||" }
cb.3 = { \afterGrace 2 d,2 { e,16 f, } \acciaccatura { g,16 } a,2. }
dr.3 = \drummode { r1 }
% === BAR 4 ===
vn.4 = { c''1\breve\startTrillSpan c''\stopTrillSpan }
cb.4 = { \transpose c d { c4 d e f } }
dr.4 = \drummode { r1 }

vnMusic = { \vn.1 | \vn.2 | \vn.3 | \vn.4 | }
cbMusic = { \cb.1 | \cb.2 | \cb.3 | \cb.4 | }
drMusic = \drummode { \dr.1 | \dr.2 | \dr.3 | \dr.4 | }
verseWords = \lyricmode { Glo -- ry to the __ high -- est, _ "and peace" }
chorus = \repeat volta 2 { \vnMusic } \alternative { { c'1 } { d'1 } }

\score {
  <<
    \new Staff = "violin" \with { instrumentName = "Violin" } \vnMusic
    \new Voice = "vw" { \vnMusic }
    \new Lyrics \lyricsto "vw" \verseWords
    \new Staff \with { instrumentName = "Bass" } { \cbMusic }
    \new DrumStaff \drMusic
  >>
  \layout { \context { \Score \override SpacingSpanner.common-shortest-duration = #(ly:make-moment 1/8) } }
  \midi { \tempo 4 = 72 }
}
