\version "2.26.0"
\language "english"

\header { title = "Slurs Leaping onto Signs" tagline = ##f }

% A slur over a leap onto a note or chord that carries an accidental: the slur runs from its
% first note to its second and clears the sign; its start does not leave the first note for the
% sign. Upper staff: single notes, leaps up (slur above) and down. Lower staff: a low chord to
% a higher chord with signs, then leaps down below the staff (slur below).
% Bars 5 and 6: leaps onto chords with three stacked signs, and a leap in sixteenths onto a
% sign: the slur climbs past the outer sign with white between them, not along its stem.

upper.1 = { c''8( ef''8) c''8( gf''8) c''8( bf''8) c''8( ef'''8) }
upper.2 = { c''4( ef''4) c''4( gf''4) }
upper.3 = { c''4( bf''4) c''4( ef'''4) }
upper.4 = { ef'''8( c''8) bf''8( c''8) g'8( bf'8) g'8( df''8) }
upper.5 = { c'4( <ef'' gf'' bf''>4) d'4( <df'' gf'' bf''>4) }
upper.6 = { g'8( <ef'' af'' cf'''>8) f'4( <ef'' gf'' bf''>4) c'16( ef''16 af''16 c'''16) }

lower.1 = { a,8 <ef gf>8( <c' ef' gf'>8) r8 bf,8 <g ef'>8( <b ef' g'>8) r8 }
lower.2 = { <ef gf>8( <c' ef' gf'>8) <ef g>8( <c' e' g'>8) f8( ef'8) f8( g'8) }
lower.3 = { gf8( ef,8) ef8( ef,8) bf8( gf,8) g8( fs,8) }
lower.4 = { ef,4( gf,4) ef,4( bf,4) }
lower.5 = { c4( <ef' gf' bf'>4) c4( <cs' fs' as'>4) }
lower.6 = { g,8( <ef af cf'>8) f,4( <ef gf bf>4) c,16( ef16 af16 c'16) }

rightHand = {
  \clef treble \key c \major \time 4/4
  \upper.1 | \upper.2 | \upper.3 | \upper.4 | \upper.5 | \upper.6 | \bar "|."
}
leftHand = {
  \clef bass \key c \major \time 4/4
  \lower.1 | \lower.2 | \lower.3 | \lower.4 | \lower.5 | \lower.6 | \bar "|."
}

\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff = "upper" \rightHand
    \new Staff = "lower" \leftHand
  >>
  \layout {}
  \midi {}
}
