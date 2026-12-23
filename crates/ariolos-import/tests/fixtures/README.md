# Test fixtures of ariolos-import

Every file here is a short test score: scale, arpeggio and chord patterns, one to twenty-one
bars, with placeholder titles and words.

- `constructs.musicxml`: hand-written MusicXML with one of each construct the reader handles
  (transposing part, grand staff with two voices, drum set, pickup, repeat with endings,
  lyrics, chord symbols, figured bass).
- `named_track.mid`, `piano_waltz.mid`, `trio_meter_change.mid`: Standard MIDI Files (format
  1) with a named clarinet track of twelve notes, a piano waltz in one track with loosely
  timed onsets, and flute, cello and drums with a meter and tempo change.
- `*.musescore.musicxml`: the MusicXML that MuseScore Studio 4.7.3 exports (its `<software>`
  element) after importing the MIDI file of the same name.
- `musescore_*.musicxml`: the MusicXML that MuseScore Studio 4.7.3 exports for four test
  scores of one to eight bars (chords, tuplets and a hairpin; two lyric verses; a repeat with
  two endings; a song with piano).
- `ly/*.ly`: LilyPond sources, one notation construct each. `ly/*.midi` is the MIDI file
  LilyPond 2.26.0 writes for the source of the same name:
  `lilypond -dno-print-pages -o NAME NAME.ly`.
- `imported/constructs.ly`, `imported/musescore_repeat_alternatives.ly`: the text the importer
  gives for the MusicXML file of the same name. `imported/*.midi` is LilyPond 2.26.0's MIDI
  of that text; `constructs_wrong_pitch.midi` is the MIDI of `constructs.ly` with
  `<fs' a'>2.` replaced by `<fs' as'>2.`. The tests compare the stored text with the
  importer's (comments and spacing aside); when they differ, store the new text and make the
  MIDI files again.
