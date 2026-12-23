# Edit actions

`ariolos edit` and `ariolos preview-edit` take one change as a JSON object. This page describes every action, its fields and its limits. `ariolos docs --edit` prints it. For new music or longer passages, editing `score.ly` as text is simpler. The [CLI reference](cli.md#edit-operations) has a table of all actions.

When the rhythm is known, `ariolos events` includes the event's `onset` within its bar in 512ths of a whole note. The first onset is zero. Tuplet onsets can be fractional. Continue to address edits by stream, bar label, event index and head.

Read `events` or `settings` first. Pass the returned hash and one JSON object as separate arguments to `edit`. A stale hash fails. Ariolos validates and engraves the candidate before saving the revision. The response includes the new hash and selection focus. Read events again after edits, especially when timing, markings or bar numbers change.

Use the returned `stream` and `bar` strings and zero-based event `index`. For chord tones, `head` is the zero-based position in `pitches` in source order. It defaults to 0. This change writes middle C on the first beat of a fresh piano template.

```json
{"action":"input","stream":"upper","bar":"1","index":0,"head":0,"pitch":"c'","duration":"4"}
```

- Notes of a voice in a bar where it moves to the other staff of its piano (`\change Staff`) are not listed in `events`, and an edit of them is refused with `unsupported_edit`. Edit such a bar as text. The `bars` action inserts, duplicates and removes such bars like any other.
- `input` takes an absolute English `pitch` or `r` and a duration string such as `"4"`, `"4."` or `"4.."` for a plain, dotted or double-dotted quarter. Use `duration` to change only the value. `pitch` replaces a tone, `add` adds a chord tone, `delete` removes one, and `rest` replaces the event with a rest. `transpose` takes `semitones` of 1, -1, 12 or -12.
- To enter a chord in one step, supply `pitches` instead of `pitch` in an `input` change. For example, `"pitches":["c'","e'","g'"]` and `"duration":"4"` write a C major quarter chord. Use 1-12 distinct sounding pitches. Start on an unmarked rest, including an offset in a long rest, or insert before existing music. A chord carried across a barline ties all its tones together.
- `input` accepts `"mode":"insert"` to shift subsequent music. By default the operation may continue into following bars. Set `"acrossBars":false` to stay in the current bar. The returned focus is on the last written fragment. Omit `mode` or use `"mode":"replace"` for ordinary step input.
- `accidental` takes a string `value`. Use `ff`, `f`, `natural`, `s` or `ss` for double flat through double sharp on the selected letter. Use `enharmonic` to respell the same sounding pitch. The display options `force`, `cautionary` and `auto` affect only the selected head.
- `tie` toggles a tie for the whole note or chord. It can extend the note or chord into a following rest. `headTie` toggles only one chord tone. It needs one exact match in the next note or chord in the same voice. To write a continuation into an unmarked rest, include an explicit `duration` such as `"4"`. Studio then selects the newly tied note and advances the input cursor. Without `duration` the command leaves rests alone. Removing one arc from a whole-chord tie preserves the other pitches and their direction.
- When correcting one pitch, `pitch`, `transpose` and pitch or spelling changes with `accidental` follow its ties in both directions. Other chord tones stay put. An ambiguous match or a duplicate pitch anywhere in that chain blocks the correction.
- `dynamic`, `articulation` and `fingering` take a string `value`, such as `"mf"`, `"-."` or `"3"`. Use `fingering` for the whole note or chord and `headFingering` with `head` for an individual chord tone. Both accept `"0"` through `"5"`. Use `""` to remove a marking. To move an event-level marking, supply `to` with stream, bar and index in the same voice and omit `value`.
- In `events`, `chord` identifies a chord. `headMarks` follows `pitches` and reports each head's `fingering`, `tied` and accidental `suffix` (`!`, `?` or empty). The top-level `fingering` and `tied` describe the whole event.
- To address a specific marking, pass its zero-based `markIndex` in `postMarks`. These positions match the engraver's `/mN` anchors. A tremolo takes the first slot when present. Chord-tone fingerings follow and include a `head` field. Use `direction` set to `up`, `down` or `auto` without `value` to position the selected digit or articulation. Read `markDirections` at the same index. For a `fingering` move to a pitched head pass `to` with `stream`, `bar`, `index` and `head` (zero for a single note). A populated target requires explicit `swap` set to true. Ties and beams are excluded. Count null entries when indexing but select only a supported marking of the requested kind.
- `range` adds an inclusive `end` with bar and index to the first event's address. Work forward in one voice. Set `operation` to `transpose` with semitones, `clear` for rests, or `copy` with a `to` address including the target stream. Copy complete tuplets. Start the copy on an unmarked rest at the same beat outside any existing tuplet.
- To exchange two passages of equal duration in this revision, use `range` with `operation` set to `exchange`. The inclusive source selection determines how much music to take from `to`. Different event counts are allowed. Use one voice per staff. An offset or partial final rest is possible in plain rests. Neither passage may cross a protected boundary or cut through a note. Omit `replace`, `retainEnd` and `scale`. Preview both places, then use the same request and revision to save once. The result selects the transferred music at the destination.
- For flexible placement, use `range` with `operation` set to `place` (copy) or `move`. The `to` address includes the stream, bar and index. Set `to.offset` in 512ths of a whole note from the start of an unmarked rest. Omit `scale` for the written duration or choose `"half"` or `"double"`. The destination needs free rests by default. Review `preview-edit` with `"replace":true` before intentionally overwriting entire events. If placement ends within a plain destination note or chord, review `"replace":true,"retainEnd":true` to rearticulate the remainder at the end of the pasted passage. Include whole spans and groups, avoid overlaps and allow enough bars. A move clears the source and fills the destination in one revision. The response includes `focus` and `selectionEnd` for the placed material and, if its indices changed, `clipboard` with the updated source range.
- For `range` with `operation` set to `interval`, supply signed diatonic `steps` from -14 to 14. Two steps means a third. Omit `semitones` to follow the local key, or specify the sounding distance too, for example `"steps":2,"semitones":3` for a minor third up. Alternatively supply `targetKey` in English pitch spelling and `direction` as `closest`, `up` or `down`. The opening major or minor key determines the interval. Key signatures do not change. Set `"includeHarmony":true` to apply the interval to canonical chord symbols on the selected notes and rests. The CLI leaves symbols untouched when the flag is absent. The desktop Transform dialog enables the option when it finds symbols. In C major, `"steps":1` moves Cmaj7/E to Dmaj7/F. Adding `"semitones":2` gives Dmaj7/F#. Qualities and N.C. remain unchanged. A chord symbol requiring a double accidental stops the edit before it is saved.
- `{"action":"transposeBars","bar":"2","endBar":"3","targetKey":"d","direction":"closest","includeHarmony":true}` transposes both written keys and music on all pitched staves. Use printed bar labels, including pickup `"0"`. Omit `endBar` for one measure. Choose `closest`, `up` or `down`. Alternatively replace both `targetKey` and `direction` with signed `steps` and `semitones` for a fixed interval. Omit stream, voice, event and head. The starting major or minor key determines the interval. Subsequent modulations follow it. The next bar keeps its original key. With volta repeats, include the entire score. Include complete ties and glissandi. Studio chord symbols move by default, including slash basses. Set `includeHarmony` to false to leave them in place. Accompaniment can sustain the last symbol beyond the selection. Preview before applying.
- `moveToVoice` moves the selection into unmarked rests at the same time. `swapVoices` exchanges whole bars. Use an optional inclusive `end` and the one-based destination `voice` (1-4) on the same staff. Either action can add the next missing voice. A change to playback blocks the edit.

```json
{"action":"range","operation":"place","stream":"upper","bar":"1","index":0,"end":{"bar":"1","index":1},"to":{"stream":"lower","bar":"2","index":0,"offset":128},"scale":"half"}
{"action":"range","operation":"exchange","stream":"upper","bar":"1","index":0,"end":{"bar":"1","index":1},"to":{"stream":"lower","bar":"2","index":0}}
```

- Select a phrase and press J for spelling options. For the CLI use `action` set to `range`, an inclusive `end`, `operation` set to `respell` and `spelling` set to `key`, `sharps` or `flats`. Include entire ties. Pitches keep their sounding octave.
- Shift + Enter → Rests uses `range` with `operation` set to `regroupRests`. Groups of unmarked rests follow the meter. Use the returned `selectionEnd` for the updated last index.
- To group existing events, set `action` to `range`, `operation` to `regroup` and pass `actual` and `normal`. For example, 3 and 2 group three eighths into one quarter. Select a whole group to change the ratio. Use 1 and 1 to restore regular values and keep every note. Both ends must be in one measure, and any extra time must fit into subsequent unmarked rests.
- To change filtered heads, send `action` set to `batchPitches` and `targets` with the exact current `stream`, `bar`, `index`, `head` and `pitch` from `events`. Provide either `semitones` (1, -1, 12, -12) or `spelling` (`sharps` or `flats`). Include all heads along each affected tie. All pitches of a chord are validated together before saving.

```json
{"action":"batchPitches","semitones":1,"targets":[{"stream":"melody","bar":"1","index":0,"head":0,"pitch":"c'"},{"stream":"melody","bar":"1","index":2,"head":0,"pitch":"e'"}]}
```

- To apply an articulation to selected notes, send `batchArticulation` with the same exact head targets and an articulation `value`. Each chord counts once, including when you select several of its heads. Existing markings remain unchanged when filling gaps. If every selected attack already has the marking, the same command removes it from all selected attacks. Ties stay intact. This is a toggle, so always use the reviewed revision hash.

```json
{"action":"batchArticulation","value":"->","targets":[{"stream":"melody","bar":"1","index":0,"head":0,"pitch":"c'"},{"stream":"melody","bar":"1","index":2,"head":0,"pitch":"e'"}]}
```

- To edit matching marks together, send `action` set to `batchMarks`, a `role` of `dynamic`, `articulation` or `fingering`, the exact current `from`, the new `value` (empty string to remove), and `targets`. Each target uses the source event address and its zero-based `markIndex` from `postMarks`. Check the preview and submit against the same revision. A stale or conflicting target blocks the entire operation. For a selection of different original values of the same role, omit the top-level `from` and include `from` on every target. Even a target already at the replacement value is verified. For example, combine a piano dynamic in bar 1 and a forte dynamic in bar 3 into one change to mezzo forte.

```json
{"action":"batchMarks","role":"dynamic","value":"mf","targets":[{"stream":"melody","bar":"1","index":0,"markIndex":0,"from":"p"},{"stream":"melody","bar":"3","index":2,"markIndex":0,"from":"f"}]}
```

- For lines, use `slur`, `phraseSlur`, `crescendo`, `decrescendo`, `trillSpan` or `pedal`. Repeat the operation on the same endpoints to remove the line. To move one endpoint, address the existing line exactly and add either `moveStart` or `moveEnd` with the new bar and index. Hairpins can start or end at a rest, even a whole-bar rest. Two adjacent hairpins can share an explicit stop or a dynamic. Removing that dynamic preserves the stop as `\!`. A new dynamic inside an existing hairpin is rejected. Move the endpoint first.
- `append` takes an optional stream for focus and adds a measure outside any final repeat. `insertBar`, `duplicateBar` and `removeBar` take stream and bar. Choose a bar outside a repeat for these three actions. All affect every staff. Insertions and duplicates follow the indicated bar.
- With `settings`, send only the fields you change. Use single-line strings for `title`, `subtitle`, `composer`, `poet` and `opus`, a positive integer for `tempo`, an English tonic for `key`, and `major` or `minor` for `mode`. Supply `meter` only if `meterEditable` is true. The example below sets a 3/4 meter and E-flat major on an empty piano score.

```json
{"action":"settings","tempo":112,"key":"ef","mode":"major","meter":"3/4"}
```

- `source` takes the complete score text in a `source` string. Use this for supported Strict notation outside the graphical tools.

For example, given `upper.1 = { <c'-1 e'-3 g'-5>2 <b e' a'>2 }`, tie only the two E notes with the following change. The first chord becomes `<c'-1 e'-3~ g'-5>2`.

```json
{"action":"headTie","stream":"upper","bar":"1","index":0,"head":1}
```

To make a triplet of eighths on the first beat of the empty piano template, pass the following change to `edit`.

```json
{"action":"tuplet","stream":"upper","bar":"1","index":0,"duration":"4","actual":3,"normal":2}
```

- `duration` is the total time occupied by the group, defaulting to the selected event's duration. Write `actual` notes in the time of `normal` notes (defaults 3 and 2). Dividing the total by `normal` must yield a writable note value. Enter each resulting note with its written duration, here `"8"`.
- Group members have `tuplet.actual`, `tuplet.normal`, `tuplet.start` (the first event's index), `tuplet.count` (current number of events) and `tuplet.index` (zero-based position in the group). Changing note lengths can change the count without changing the ratio. Use `untuplet` at any member to dissolve a group under the same conditions as in Edit.

To add a second voice on that staff in this bar, read the new hash and apply the following change.

```json
{"action":"addVoice","stream":"upper","bar":"1","index":0}
```

- Add an optional inclusive `end` to fill only the selected beats with printed rests. For four quarter notes, `{"action":"addVoice","stream":"upper","bar":"1","index":2,"end":{"bar":"1","index":3}}` creates a branch containing `s2 r2`. Both ends use global event indices within the same bar and voice. Use identical indices for one event. Invisible skips preserve time outside the passage and occupy indices. Focus lands on the first visible rest. The edit checks that MIDI remains unchanged.
- `addVoice` appends the next voice filled with rests. Its returned focus identifies the rest at the selected onset, falling back to the start of the tuplet or bar. `removeVoice` removes only the final voice and only when it is empty. Optionally supply its one-based `voice` number to guard against removing a different voice. Both actions take an existing event address in this bar.
- In a multi-voice bar, `events` includes the one-based `voice`, `voiceCount`, zero-based `voiceIndex` within the voice and `onset` from the start of the bar in units of 1/512 of a whole note. Tuplet onsets can be fractional.
- To hide an unmarked rest, use `action` set to `restVisibility` with `visible` set to false. Hidden rests have no printed anchor. The first event's `hiddenRests` lists restorable addresses. Send the address and `visible` set to true to print it again. Keep one visible event per stream.
- For a group use `batchRestVisibility` with `visible` and 1-512 distinct targets. Every target requires `stream`, `bar`, the global event `index` and the one-based `voice` (1 in single-voice music). When hiding rests, select printed events with `freeRest` and without `visibilityLocked`. To restore a group, read the current `hiddenRests`. All targets must have the opposite visibility before the edit. A conflict at any position blocks the group. Preview and edit with the same revision.

```json
{"action":"batchRestVisibility","visible":false,"targets":[{"stream":"upper","bar":"1","index":1,"voice":1},{"stream":"lower","bar":"2","index":3,"voice":2}]}
```
- For every event address, including range endpoints and destinations, use the returned `index`. It counts in source order across all voices in this stream and bar. A chord occupies one position, each tuplet member one, and a spacer consumes a position even if omitted from the editable events. In the example the triplet rests and two following rests occupy indices 0-4. The new voice starts at `index` 5, `voiceIndex` 0 and `onset` 0.

## Editing whole measures

Use the current hash with `preview-edit` and then `edit` for one action. Read the new hash after every save. Bar labels are strings. An `endBar` is inclusive. These examples are independent and require the indicated staves and enough measures.

| Action | Scope |
| --- | --- |
| `bars` | All staves. Use `insertBefore` before `bar`, `insert` after it, or `append` at the end. Optional `count` is 1-128. For `duplicate` and `remove`, use `bar` and optional `endBar` instead. Leave at least one full measure. |
| `splitBar` | Split before the specified event on every staff. Notes sounding through the boundary are tied. New local meters are printed. |
| `joinBars` | Join through `endBar`, by default the next measure. Preserve existing ties. Unsupported rhythms, interrupted groups or structural changes may prevent the edit. |
| `staffRange` | Use `clear`, `place`, `move` or `exchange` with `streams`, `bar` and optional `endBar`. Set `to.bar` for a transfer and optionally `to.streams` in matching order. By default all voices travel together. Omit `replace` for exchanges. Lengths must match. A line crossing a transferred voice boundary prevents the edit. |
| `staffRange` with `explode` or `implode` | Select 2-4 adjacent pitched staves in printed order. Omit `to`, `replace` and `voices`. Split the chords on the first staff from highest to lowest into single lines, or collect matching single-note rhythms into chords on the first staff. |
| `staffMarks` | Toggle an `articulation` on all pitched events or set a `dynamic` on the first onset of each selected stream. For a different existing dynamic, preview the replacement first. |

```json
{"action":"bars","operation":"insertBefore","bar":"1","count":2}
{"action":"bars","operation":"duplicate","bar":"1","endBar":"2"}
{"action":"splitBar","stream":"upper","bar":"1","index":1}
{"action":"joinBars","stream":"upper","bar":"1","index":0,"endBar":"2"}
{"action":"staffRange","operation":"place","streams":["upper","lower"],"bar":"1","endBar":"2","to":{"bar":"3"}}
{"action":"staffRange","operation":"exchange","streams":["upper"],"bar":"1","endBar":"2","to":{"bar":"3","streams":["lower"]}}
{"action":"staffRange","operation":"place","streams":["upper"],"bar":"1","to":{"bar":"3","streams":["lower"]},"voices":[{"from":2,"to":1}]}
{"action":"staffRange","operation":"explode","streams":["upper","lower"],"bar":"1","endBar":"2"}
{"action":"staffRange","operation":"implode","streams":["upper","lower"],"bar":"1","endBar":"2"}
{"action":"staffMarks","operation":"dynamic","streams":["upper","lower"],"bar":"1","value":"mf"}
{"action":"staffMarks","operation":"articulation","streams":["upper","lower"],"bar":"1","endBar":"2","value":"-."}
```

Use `explode` only when all lower staves in the selection contain unmarked rests. Allow one staff for every sounding pitch. Missing tones become rests. With `implode`, each sounding line needs the same rhythm, including tuplet groups. Silent measures are allowed. The lower staves become full-bar rests. Keep complete beams, ties and slurs in the selection. Duplicate pitches, ties changing staff on distribution, multiple voices per staff and ambiguous expression changes prevent this edit. Preview before applying. If `summary.staffDynamics` is true, the new staff’s existing dynamics may change the volume of moved notes.

For pitched staves, `staffRange` accepts an optional `voices` list with `place`, `move` or `exchange`. Use one to four one-based pairs. Each source and each destination can appear only once. The same mapping applies to every selected bar and staff. Source voices must exist throughout. A paste or move can add consecutive voices up to 4. An exchange needs existing voices on both sides. Overlapping blocks require disjoint source and destination voices. Untouched branches retain their music. Shared dynamics or pedal affecting another voice may prevent the edit. A move leaves rests in the source voice.

Pass one object at a time. Use `"replace":true` only when intentionally replacing music or dynamics at the destination. For a semitone or octave shift with `batchPitches`, `"includeGrace":true` moves the attached grace notes with their principal notes. Select every head of each chord in the targets. Do not list the grace notes as separate heads.

## Rest entry and grace notes

Start with a fresh piano template. To place middle C on beat three of the upper staff, use `input` with a positive integer `offset` in units of 1/512 of a whole note. Count from the start of the selected rest. Omit `offset` to start at its beginning.

```json
{"action":"input","stream":"upper","bar":"1","index":0,"pitch":"c'","duration":"4","offset":256}
```

The bar becomes `r2 c'4 r4`. The offset must fall strictly inside a free rest outside tuplets. The note can extend into adjacent free rests in the same bar and voice. The remaining durations must be writable as rests.

Read `events` again. Middle C is now at `index` 1. This change adds two grace notes before it.

```json
{"action":"grace","stream":"upper","bar":"1","index":1,"kind":"acciaccatura","notes":[{"pitch":"d'","duration":"8"},{"pitch":"e'","duration":"8"}]}
```

Use `kind` of `acciaccatura`, `appoggiatura`, `grace` or `slashedGrace`. Supply the entire ordered list of 1-16 plain notes with explicit durations from `"1"` to `"128"` and up to two dots. The main note or chord keeps its `index` and reports the group in `grace`. The optional `engravingIndex` also counts grace notes in the printed score. Always address edits by `index`. In a linear score you can also use `grace` on a principal in two to four equal-length simultaneous voices. Use the event’s staff-wide `index` even for the second voice. Spacers count toward this address. An incoming tie or glissando and a conflicting unison with another voice block insertion. An attack in a non-nested tuplet in a linear score also accepts grace notes. When present, `graceLimit` gives the maximum playable count on that attack. A 128th-note triplet fits ten. A tuplet starting on an invisible rest may have an inspection-only bracket. For an event reporting `voiceLimited` or `tupletGraces`, correct pitches, accidentals, fingerings, articulations, dynamics, text or chord symbols in place. Use the source for structural changes or moving marks.

To delete one grace note, send the shortened list. To remove the group, send `"remove":true` in place of `kind` and `notes`. Edit multi-voice measures, grace groups inside tuplets and decorated grace notes in the source. An incoming tie or glissando blocks group edits.

## Drum staves

On a drum staff, `events` lists the instruments of each hit in `drums`, and edits use the action `drum`. In a project from the `jazz` template, this change writes bass drum and closed hi-hat as an eighth note at the start of the drum part.

```json
{"action":"drum","operation":"input","stream":"drumPart","bar":"1","index":0,"drums":["bd","hh"],"duration":"8"}
```

The bar becomes `<bd hh>8 r8 r4 r2`. Use the drum names of the pads, such as `bd`, `sn`, `hh`, `hho` or `cymr`. The other values of `operation` work on an existing hit:

- `add` with `value` adds an instrument at the same onset.
- `replace` with `head` and `value` changes one instrument of the hit. `delete` with `head` removes one.
- `duration` with `duration` changes the note value.
- `toggleArticulation` with `value`, for example `"->"`, sets or removes an articulation.
- `rest` replaces the hit with a rest. Remove its articulations and ties first.

## Step input across barlines

In two empty 4/4 measures, start a half note on beat four of the first bar. Studio uses `acrossBars` for step input on free rests. The CLI keeps the edit within one bar unless you opt in.

```json
{"action":"input","stream":"melody","bar":"1","index":0,"pitch":"f'","duration":"2","offset":384,"acrossBars":true}
```

The two bars become `r2 r4 f'4~` and `f'4 r4 r2`. The two quarters sound once. The result focuses the final tied note in bar 2. Read `events` again and continue from the following rest. Every consumed position must be a plain rest in the same voice. A jump, an occupied position, or the end of the score prevents the edit. The write and its undo each cover the entire note.

## Tied chords

Continue the half note from the preceding example. Use the latest file hash for every operation. Apply these edits one at a time.

```json
{"action":"add","stream":"melody","bar":"2","index":0,"pitch":"a'","scope":"chain"}
```

```json
{"action":"add","stream":"melody","bar":"2","index":0,"pitch":"c''","scope":"chain"}
```

```json
{"action":"tiedDuration","stream":"melody","bar":"2","index":0,"duration":"2."}
```

All three pitches start together on beat four. They sound for three quarter notes. The CLI returns the first fragment and the corresponding head. `tiedDuration` also works from an untied note. It can extend across existing bars or return time to rests. Whole ties require the same set of written pitches. Tuplets, individual ties and markings that would be lost or moved block this edit.

For `add`, `delete` and `rest`, omit `scope` or use `"local"` to change only the addressed event. The editor removes only ties that lose an endpoint. `"chain"` applies the change to every fragment connected by whole ties in this voice, matching reordered heads by pitch.

```json
{"action":"commonTies","stream":"melody","bar":"1","index":2,"end":{"bar":"2","index":0}}
```

Use `commonTies` with an inclusive `end` to connect matching pitches in adjacent events. Without `end`, it examines only the next pair. A partial selection of ties gains the missing connections. A fully connected selection loses its internal ties. Rests break the chain. A jump, an ambiguous unison or a change that would displace lyrics blocks the edit.

## Lyrics

Use a linear score with one melody per pitched staff. Within a `StaffGroup` or `PianoStaff`, put each `Lyrics` context immediately after the staff containing its named `Voice`. The editor keeps the verses with that staff when instruments move or you open linked parts. Drum staves can accompany the singer. For polyphony within a staff or custom lyric commands, edit the source. Rests, grace notes, tied continuations and subsequent notes under a slur take no syllable. A chord counts once. A phrasing slur leaves the notes separate.

In `events`, each sung note has a zero-based `lyricIndex`. The first one in each stream also carries `lyrics.slots` and `lyrics.verses`. Address a sung note using its normal `stream`, `bar` and `index`. Choose an existing `verse` or the next number, starting at 1 and ending at 8.

For `melody.1 = { c'4 d'4 e'4 f'4 }`, the following change writes a whole verse from the first sung note. Studio creates a named voice if needed and attaches the `\lyricmode` variable with `\lyricsto`.

```json
{"action":"lyrics","stream":"melody","bar":"1","index":0,"verse":1,"text":"Ah __ _ Hel-lo"}
```

In `score.ly` this reads `Ah __ _ Hel -- lo`. The extender `__` belongs to “Ah”. Each separate `_` leaves one sung note free. Unused positions at the end are filled with skips. Quote a literal hyphen or a phrase on a single note, as in `"non-stop"` or `"my heart"`. Use one line of plain text, up to 80 Unicode characters per syllable, 4,096 positions per voice and 16,384 characters per verse including the written separators and skips.

To change only the last syllable, refresh `events` and pass `value` instead of `text`.

```json
{"action":"lyrics","stream":"melody","bar":"1","index":3,"verse":1,"value":"lo!"}
```

Set `hyphen` or `extender` to `true` for one connector, or set both to `false` to clear it. Omitting both preserves an existing connector. Use `"value":""` to clear a position or `"remove":true` alone with the address, action and verse to delete the verse. If Studio rejects a note edit because it would shift the lyrics, update the music and words together in `score.ly` and check the result.

## Staff text, markings and beams

The examples use `upper.1 = { <c'-1 e'>8 d'8 e'8 r8 g'2 }`. Pass one change at a time to `edit` and refresh `events` between changes.

**Chord symbols** use the Ariolos text anchor at the written event. The canonical form is `^\markup { \bold "Cmaj7/E" }`. Only this form with a recognized symbol above the staff is editable as harmony. Keep ordinary instructions as plain text. B means B natural, Bb means B flat. The input also accepts H for B natural. Sharp and flat signs are stored as printable # and b.

```json
{"action":"harmony","stream":"upper","bar":"1","index":0,"value":"Cmaj7/E"}
```

To enter Dm7 a quarter after the start of a held note, use an explicit split. The offset is measured in 512ths of a whole note from the addressed event. An existing chord symbol stays on the first fragment. The second receives Dm7 and becomes the new focus.

```json
{"action":"harmony","stream":"upper","bar":"1","index":4,"offset":128,"split":true,"value":"Dm7"}
```

This changes the notation. A held pitch or full chord is tied across the new boundary. A rest becomes two rests. Both pieces need a single written duration. Use a simple single-voice measure without tuplets, explicit beams, other attached signs or open spans. Scores with lyrics or repeats and ties across a barline are protected. Omit `markIndex` for the split. Read the updated addresses before continuing.

Re-read `events` after each edit. Look for `kind: "harmony"` in `postMarks`. Its zero-based index is the `markIndex` for subsequent edits. Pass `value` to replace the symbol, an empty string to remove it, `semitones` to transpose the root and slash bass, or `to` to move it. Use one operation at a time. An occupied destination is protected.

```json
{"action":"harmony","stream":"upper","bar":"1","index":0,"markIndex":1,"semitones":2,"preferFlats":false}
```

**Staff text** can attach to a note, chord or rest. Omit `markIndex` to add another instruction. Enter a single line of up to 160 Unicode characters in `value`. Use normal JSON escaping for quotes and backslashes. Studio quotes the text for the score. A new instruction defaults to `"up"`. Use `"down"` for placement below.

```json
{"action":"text","stream":"upper","bar":"1","index":0,"direction":"down","value":"poco \"dolce\""}
```

In this example the chord's digit occupies `postMarks[0]`, so the new text is at `markIndex` 1. Its slot reports `kind` as `"text"`, the decoded `value` and the `direction`. Include the index to replace that instruction. Omit `direction` to keep its placement, or set `value` to `""` to delete it. To move it to the eighth rest, supply `to` in the same voice and omit both `value` and `direction`. The destination can carry other instructions with different text.

```json
{"action":"text","stream":"upper","bar":"1","index":0,"markIndex":1,"to":{"stream":"upper","bar":"1","index":3}}
```

**Markings** can be applied across a phrase. The following change adds staccato wherever it is missing, skipping rests. If all pitched events already have it, the operation removes only staccato. Other symbols stay in place. To combine several signs on one note or mark a single rest, set both endpoints to that event. To replace one printed sign, set `action` to `"articulation"` and supply its `markIndex` and the new `value`.

```json
{"action":"range","stream":"upper","bar":"1","index":0,"end":{"bar":"1","index":4},"operation":"articulation","value":"-."}
```

The table gives the literal articulation values. Double each backslash in a JSON string, as in `"\\fermata"`.

| Group | Values |
| --- | --- |
| Staccato, accent, tenuto, marcato, staccatissimo, portato, stopped | `-.`, `->`, `--`, `-^`, `-!`, `-_`, `-+` |
| Expression and fermatas | `\espressivo`, `\veryshortfermata`, `\shortfermata`, `\fermata`, `\longfermata`, `\verylongfermata`, `\henzeshortfermata`, `\henzelongfermata` |
| Trill, mordent and turns | `\trill`, `\mordent`, `\turn`, `\reverseturn`, `\haydnturn`, `\slashturn` |
| Other ornaments | `\prall`, `\prallprall`, `\prallmordent`, `\upprall`, `\downprall`, `\upmordent`, `\downmordent`, `\prallup`, `\pralldown`, `\lineprall` |
| Playing techniques | `\upbow`, `\downbow`, `\flageolet`, `\open`, `\halfopen`, `\snappizzicato`, `\thumb` |
| Printed navigation signs | `\segno`, `\coda`, `\varcoda` |

**Copying dynamics to another staff** uses the first and last event of the selection. Match its dynamics and complete hairpins by bar and beat. This example starts at the first event of bar 1 and includes the second event of bar 2.

```json
{"action":"copyDynamics","stream":"upper","bar":"1","index":0,"end":{"bar":"2","index":1},"to":{"stream":"lower","voice":1}}
```

The destination needs an onset at each marked beat, including the end of each hairpin. A rest is valid. Identical marks stay in place. A conflict or a partial hairpin cancels the entire operation. The focus is the first affected event on the destination staff.

For multiple destinations, pass a nonempty array in `to`. Each staff can occur once and must differ from the source. Pick a voice per staff (default 1). The example copies one bar of dynamics from the first violin to the second voice of violin II and the viola. Studio checks the entire request before saving one revision. Conflicts identify the destination by its 1-based position in the array. Focus goes to the first changed event of the first changed destination in request order.

```json
{"action":"copyDynamics","stream":"violinOne","bar":"1","index":0,"end":{"bar":"1","index":3},"to":[{"stream":"violinTwo","voice":2},{"stream":"violaPart"}]}
```

**Moving a shared dynamic** uses `moveHairpinTransition`. In `c'4\p\< d'4 e'4\f\> f'4\p`, move the forte and both adjoining hairpin ends to D with a single edit. Supply the original dynamic's `markIndex` and `from`. Choose an unoccupied position inside either adjoining hairpin, in the same voice. A regular `dynamic` edit still protects open hairpins.

```json
{"action":"moveHairpinTransition","stream":"melody","bar":"1","index":2,"markIndex":0,"from":"f","to":{"stream":"melody","bar":"1","index":1}}
```

**Lines** normally start and end on the first and last pitched events of the selection. For `pedal` the endpoints count even if they are rests. This change presses the pedal on the opening chord and releases it at the start of the eighth rest.

```json
{"action":"range","stream":"upper","bar":"1","index":0,"end":{"bar":"1","index":3},"operation":"pedal"}
```

The start event now reports `pedalEnd`. To delay the release until the final G, add `"moveEnd":{"bar":"1","index":4}` to the same request. Use a single voice for both ends. Studio refuses conflicting pedal instructions in another voice on the same staff. For a pedal change, select another pedal range starting at the previous release. The shared event carries `\sustainOff\sustainOn` and reports both `pedalStart` and `pedalEnd`. Each line can be shortened, extended to the shared beat again or removed independently. Keep the release before the new press. Trill lines are independent per voice. Remove a single `\trill` from the start note before adding a trill line.

**Single-event markings** use their own actions. For instance, the change below divides the opening eighth-note chord into four attacks. Pass `"value":""` to remove a sign. Read `postMarks` again before targeting any other sign on the chord.

```json
{"action":"tremolo","stream":"upper","bar":"1","index":0,"value":"32"}
```

| Action | String value | Placement |
| --- | --- | --- |
| `alternating` | `"8"`, `"16"`, `"32"`, `"64"`, `"128"` or `""` to dissolve | Two equally long events within one bar. For example, two quarters become `\repeat tremolo 4 { c'16 g'16 }` with eight attacks. The first event's `/m0` is the beam. Both events reserve slot 0. No ties, manual beams, grace group or tuplet. |
| `tremolo` | `"8"`, `"16"`, `"32"`, `"64"`, `"128"`, `"256"`. The CLI also accepts `"512"`, `"1024"` and `"2048"`. | Choose a subdivision shorter than the undotted note or chord value. MIDI playback is limited to 256 attacks per event. |
| `arpeggio` | `"arpeggio"` | A chord with at least two pitches. |
| `laissezVibrer` | `"laissezVibrer"` | A note or chord without outgoing ties, including ties on individual heads. |
| `glissando` | `"glissando"` | The first of two consecutive single notes in one voice. |
| `breath` | `"breathe"` or `"caesura"` | After a note, chord or ordinary rest. A full-measure rest is ineligible. |

**Beams** use the written duration, including inside tuplets. Join at least two adjacent notes or chords of an eighth or shorter in one measure and voice. This example joins the first three eighths.

```json
{"action":"range","stream":"upper","bar":"1","index":0,"end":{"bar":"1","index":2},"operation":"beam"}
```

Use `unbeam` on the complete group to restore automatic beaming before regrouping. Use `noBeam` to flag each eligible note separately. For a single note, set both endpoints to its address. In `events`, `beam` reports `"["` or `"]"` at manual endpoints, `"off"` for `\noBeam` and `""` where no instruction is written. An empty value can also occur inside a manual group.

## Clef, key and tempo changes

These three changes all address the second note on the upper staff in bar 2 of the `example` template. Apply one JSON object at a time, reading the new file hash between edits. Each setting lasts until the next change of its kind.

**Clef** affects only the selected staff. Here the opening G of bar 2 keeps its treble clef. The alto clef starts at the following E.

```json
{"action":"clef","stream":"upper","bar":"2","index":1,"value":"alto"}
```

In `events`, `clef` is the active clef and `canSetClef` reports whether Studio can edit clefs on this staff. At a written clef, `clefChange` reports the `value`, `placement` (`initial`, `bar` or `inline`) and `removable`. To remove a change, address that event and set `value` to `""`. Use a [clef name](notation.md#clefs) such as `"treble"` or `"bass_8"`. Place a change before a tuplet by selecting its first note. Edit clefs in multi-voice measures in the source.

**Key signature** starts on the first beat of bar 2, including the opening G. This example sets B-flat major on both staves. Existing pitches stay the same. Drum staves are skipped.

```json
{"action":"keyChange","stream":"upper","bar":"2","index":1,"key":"bf","mode":"major"}
```

Use an English tonic and `"major"` or `"minor"` with up to seven flats or sharps. Check `canSetKey` in `events`. The active key is in `key`. Each event in a measure with an explicit signature also has `keyChange` with `key` and `mode`. To remove a later change, send `"remove":true` in place of `key` and `mode`. Keep the initial key, including in a pickup. Use the source for independent staff keys and other modes.

**Tempo** defaults to the beginning of bar 2 for all parts. This example sets 72 dotted quarters per minute.

```json
{"action":"tempo","stream":"upper","bar":"2","index":1,"unit":"4.","bpm":72,"label":"Andante"}
```

Use a positive integer `bpm` and a written duration string `unit` from `"1"` to `"128"` with up to two dots. The optional `label` accepts one line of up to 160 characters. Omit it to preserve the existing label or supply `""` to clear it. In `events`, `tempo.explicit` distinguishes a tempo written in this bar from an inherited tempo. Send `"remove":true` in place of `unit`, `bpm` and `label` to remove a written tempo. For an onset inside the measure, look for `beatTempo` on that event and add `"atBeat":true`. The two commands below set and remove a fixed tempo at the second event, leaving the barline mark intact.

```json
{"action":"tempo","stream":"upper","bar":"2","index":1,"atBeat":true,"unit":"4","bpm":60,"label":"Andante"}
```

```json
{"action":"tempo","stream":"upper","bar":"2","index":1,"atBeat":true,"remove":true}
```

`beatTempo.explicit` identifies the written change at this event. An inherited tempo has no printed sign. Edit an existing change on the staff that owns it. Studio checks the resulting MIDI timing before accepting an edit. Use simple single-voice notes, rests or chords in a linear score without lyrics. Use the source for ranges and more complex changes.

When a tempo belongs to another staff, Studio can display and export it in a part with a matching onset. The displayed tempo is read-only in that part. Edit the command in the full score. If the part holds a note across the change and has no corresponding onset, the projection is unavailable. The score remains intact.

## Rehearsal marks

An event with `rehearsal` supports a change at the beginning of its bar. A blank value without `automatic` means the position is available. The edit writes one mark on the top staff, including when you select a lower staff. These three separate edits set an automatic letter, replace it with a section name, and remove it.

```json
{"action":"rehearsal","stream":"melody","bar":"1","index":0,"value":"","automatic":true}
```

```json
{"action":"rehearsal","stream":"melody","bar":"1","index":0,"value":"Chorus"}
```

```json
{"action":"rehearsal","stream":"melody","bar":"1","index":0,"value":""}
```

The source forms are `\mark \default` for a framed letter and `\sectionLabel "Chorus"` for a custom label of up to 40 characters. A mark is a navigation aid. It does not create a playback repeat. Use the source for nested repeats, marks inside a voice and marks on multiple staves.

To move an existing sign to an empty bar, supply only the origin event and `to.bar`. To swap two different signs add `"exchange":true`. Keep `value` and `automatic` out of both requests. The command keeps its source spelling. Automatic letters follow their new printed order. Two automatic letters or two identical fixed labels cannot be exchanged.

```json
{"action":"rehearsal","stream":"melody","bar":"1","index":0,"to":{"bar":"3"}}
{"action":"rehearsal","stream":"melody","bar":"3","index":0,"to":{"bar":"2"},"exchange":true}
```

## Pickup edits

Look for `pickup` on the first editable event in `events`. Its `duration` is empty when there is no pickup. Its `meter` is the opening meter, `values` lists the safe duration strings and `removable` indicates whether the pickup can be deleted. Each edit takes an existing event address anywhere in the score and applies to all staves.

On the `empty` template, this adds a double-dotted quarter rest before bar 1 and selects bar 0.

```json
{"action":"pickup","stream":"melody","bar":"1","index":0,"value":"4.."}
```

Read the new hash between edits. While the pickup is empty, shorten it to an eighth, then remove it with an empty value.

```json
{"action":"pickup","stream":"melody","bar":"0","index":0,"value":"8"}
```

```json
{"action":"pickup","stream":"melody","bar":"0","index":0,"value":""}
```

## Barline and repeat edits

Read `events` for the selected note or rest. Use the following examples as separate edits on a four-bar score with a `melody` stream. Refresh the hash and event addresses after each edit.

If `barline` is present, `barline.value` gives the stroke at the end of that measure. Set `value` to `"||"` for double, `"|."` for final or `""` for single. A single stroke retains the bar check. This edit writes the same boundary on all staves, including unambiguous barlines inside a repeat or an ending. At the end of the last alternative the command follows the whole group. Use the repeat action to edit the repeat signs themselves. Do not insert a stroke immediately before the start of a repeat, at an ending change or on a backward jump.

```json
{"action":"barline","stream":"melody","bar":"2","index":0,"value":"||"}
```

```json
{"action":"barline","stream":"melody","bar":"2","index":0,"value":""}
```

An event with `"repeat":{}` is available for a new repeat. Supply an inclusive `end` label. The defaults are the selected `bar` for `start` and two total passes for `count`. This example plays bars **1, 2, 3, 1, 2, 4** across all staves.

```json
{"action":"repeat","stream":"melody","bar":"1","index":0,"start":"1","end":"4","count":2,"endings":["3","4"]}
```

The resulting assembly uses each written bar reference once.

```text
\repeat volta 2 { \melody.1 | \melody.2 | }
\alternative { { \melody.3 | } { \melody.4 | } }
```

Each event in that repeat reports `repeat.start`, `repeat.end`, `repeat.count`, its zero-based `repeat.number` in written order and, when present, `repeat.endings`. To edit it, address any written bar inside the repeat. Omitted fields keep their current values. With three passes and two endings, the first ending plays twice and the second once.

```json
{"action":"repeat","stream":"melody","bar":"3","index":0,"count":3}
```

For three different endings on the same four bars, use bar 1 as the common section. This plays **1, 2, 1, 3, 1, 4**.

```json
{"action":"repeat","stream":"melody","bar":"3","index":0,"count":3,"endings":["2","3","4"]}
```

Use `"endings":[]` to repeat the whole passage without brackets. To remove the repeat while retaining its music, send `remove` alone with the action and event address.

```json
{"action":"repeat","stream":"melody","bar":"3","index":0,"remove":true}
```

- Choose 2-999 passes. For alternate endings, give at least two strictly increasing start labels as strings, up to the number of passes. Leave at least one shared measure before the first ending. Each ending continues up to the next start or through `end`. Extra passes use the first ending.
- Use consecutive written measures in the same order on every staff. Repeats may be adjacent. Overlapping, nested or inconsistent repeats block editing. The expanded playback length is checked before saving.
- Close ties, glissandi, slurs, beams, hairpins, pedal and trill lines before the start of a repeat, at each ending boundary and before leaving the repeat. These checks also apply when editing notes later.

## Time signature changes

Use `meterChange` at any editable event in the first affected bar. In `events`, `meter.meter` gives the active signature and `meter.explicit` tells you whether it is written in this bar. Choose a numerator of 1-256 and a denominator of 1, 2, 4, 8, 16, 32, 64 or 128. A change runs up to the next explicit time signature, including a repeated one, or the end of the piece. To remove a later change, use `"remove":true` in place of `meter`.

For example, start with three empty 4/4 bars in a piano score. This change sets 5/4 from bar 2 on both staves. Bars 2 and 3 receive `R1*5/4`. Its `durationTicks` is 640, so an `input` edit with `"duration":"4","offset":512` puts a quarter note on beat five.

```json
{"action":"meterChange","stream":"upper","bar":"2","index":0,"meter":"5/4"}
```

For a score with repeats, keep the numerator at most 255 and the denominator at most 64. The MIDI writer omits the time signature at 256 or 1/128. Set the meter in the common section or in an ending, without `rebar`. To change only the first ending from 4/4 to 3/4, set an explicit 4/4 in the second ending first. Then set 3/4 in the first ending. A later ending must not inherit a change that is invisible on the jump from the common section.

By default, a change in bar length requires empty bars with unmarked rests. To redistribute existing music, include `"rebar":true`, also when removing a change. For the [five-quarter example](studio.md#redistribute-music-into-new-bars), start with `melody.1 = { c'4 d'4 e'4 f'4 g'4 }` in 5/4. Use this same JSON argument with `preview-edit` and then `edit`.

```json
{"action":"meterChange","stream":"melody","bar":"1","index":4,"meter":"3/4","rebar":true}
```

The preview returns the new `source` and a `focus` at bar `"2"`, index 1. Its `summary` gives the first affected full bar (`first`), its zero-based position (`start`), the meters (`from`, `to`), bar counts (`before`, `after`), `staves` and the number of new `ties`. The CLI omits page images. To save, reuse the original hash and change with `edit`. If the file changed meanwhile, read `events` again and review a fresh preview.

Studio ties split notes and chords, adds bars across all staves if needed, renumbers later measures and fills remaining time with rests. It keeps at least the original number of bars. A pickup keeps its duration and must fit the new meter.

Rebarring supports one voice per staff, notes, chords, rests, whole-event ties, slurs, phrasing slurs and hairpins contained within a linear passage. Dynamics, common articulations, simple staff text and single-note fingerings stay on the attack. Splitting a note marked staccato, staccatissimo, marcato or portato would change its sounding length and is rejected. Use the source for lyrics, tuplets, grace notes, partial ties, manual beams, other unsupported markings, spans crossing a boundary or intervening tempo, clef or key changes.

**Beam groups** accepts a sum such as `2+2+3` in 7/8. The CLI equivalent is `"meter":"7/8","groups":[2,2,3]`, written as `\time 2,2,3 7/8`. The two or more positive integers must add up to the numerator. The active sequence is available as `meter.groups`. Use `"groups":[]` to restore automatic grouping, or specify the new groups when replacing a grouped signature with a different numerator. Changing only the groups preserves the written durations and manual beams.

## Work at written pitch

The score stores sounding pitch. Give the part and the written interval to work with the pitches a transposing player reads.

In `preview-edit` or `edit`, specify the part and written interval on a pitch-sensitive command. For example, on an empty second clarinet in the orchestra template use

```json
{"action":"input","part":"clarinetTwo","written":"bb","stream":"clarinetTwo","bar":"1","index":0,"pitch":"d'","duration":"4"}
```

Written pitch applies to input, pitch, transpose, add, accidental, batchPitches, batchArticulation, keyChange, grace, harmony and range interval, transpose or respell. Keep other edits in the original score. Use `ariolos export <project> --part clarinetTwo --written bb --pdf` or `--svg` for the printed notation. Use the plain part ID for MIDI and audio. The codes below specify the interval from concert to written pitch.

| Code | Example | Semitones |
| --- | --- | ---: |
| `bb` | Bb clarinet | +2 |
| `a` | A clarinet | +3 |
| `eb` | Alto saxophone | +9 |
| `f` | F horn | +7 |
| `bb8` | Tenor saxophone | +14 |
| `8va` | Written an octave higher | +12 |
| `8vb` | Written an octave lower | −12 |

This requires an unambiguous single pitched staff with explicit major or minor signatures. A key with more than seven accidentals or a pitch requiring a triple accidental is rejected. Playback and all other export formats keep concert pitch.

## Edit instruments

Run `ariolos ensemble <project> --json` for the file hash, current `parts` and available `catalog`. On the piano template, use this change with `preview-edit` and then `edit` at that same hash.

```json
{"action":"ensemble","parts":[{"instrument":"flute","name":"Flute I","short":"Fl. I"},{"instrument":"flute","name":"Flute II","short":"Fl. II","join":true},{"id":"upper"}],"selected":0}
```

Include all retained parts in display order. Use the existing `id` for a retained part and a catalog `instrument` for an addition. A part with `join:true` shares a bracket with the preceding part. `selected` is the zero-based part index to focus after saving. Only empty parts with unmarked rests can be removed. Omit those parts from the new list and specify their IDs in a separate `remove` array. Use the source view for nonstandard contexts or ambiguous music references. A sound change preserves all written notes.
