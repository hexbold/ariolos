\version "2.26.0"
\language "english"

\header { title = "Hand Percussion" tagline = ##f }

% Every other General MIDI drum once: bongos, timbales, congas and cuica (open and muted),
% bells and blocks, shakers and scrapers, whistles, tambourine; half and whole notes of the
% triangle, diamond and circled heads.

pc.1 = \drummode { boh4 boho4 bohm4 bol4 }
pc.2 = \drummode { bolo4 bolm4 timh4 timl4 }
pc.3 = \drummode { cgh4 cgho4 cghm4 cgl4 }
pc.4 = \drummode { cglo4 cglm4 cuim4 cuio4 }
pc.5 = \drummode { cl4 wbl4 wbh4 cb4 }
pc.6 = \drummode { agl4 agh4 tri4 trio4 }
pc.7 = \drummode { trim4 guis4 gui4 guil4 }
pc.8 = \drummode { cab4 mar4 vibs4 tamb4 }
pc.9 = \drummode { whl4 whs4 r2 }
pc.10 = \drummode { tri2 cb2 }
pc.11 = \drummode { mar2 tamb2 }
pc.12 = \drummode { <cgl cb>2 <timh wbh>2 }
pc.13 = \drummode { tri1 }

perc = {
  \time 4/4
  \pc.1 | \pc.2 | \pc.3 | \pc.4 | \pc.5 | \pc.6 | \pc.7 | \pc.8 | \pc.9 | \pc.10 | \pc.11 | \pc.12 | \pc.13 | \bar "|."
}

\score {
  \new DrumStaff \with { instrumentName = "Percussion" shortInstrumentName = "Perc." } \perc
  \layout {}
  \midi {}
}
