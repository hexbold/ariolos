'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, playback } = require('../engine.cjs')
const { editScore, listEvents } = require('../edit.cjs')

const point = (index = 0, bar = '1', head = 0) => ({ stream: 'melody', bar, index, head })
const edit = (source, end, from = point()) =>
  editScore(source, { ...from, action: 'range', operation: 'regroupRests', end })
const score = (meter, ...bars) => emptyScore('empty', 'Pausen')
  .replace('melody.1 = { R1 }', '% 🎵 r8 r8\n' + bars.map((music, i) =>
    'melody.' + (i + 1) + ' = { ' + music + ' } % r8 r8 bleibt').join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
  .replace('\\time 4/4', '\\time ' + meter).replaceAll('\n', '\r\n')
const common = (...bars) => score('4/4', ...bars)
const voices = (one, two) => '<< { ' + one + ' } \\\\ { ' + two + ' } >>'

async function verify(source, expected, end, selectionEnd, from = point()) {
  const result = await edit(source, end, from)
  assert.deepEqual(result, { source: expected, focus: from, selectionEnd })
  const [before, after, { pages }, validation] = await Promise.all([
    playback(source), playback(result.source), engrave(result.source), check(result.source),
  ])
  assert.deepEqual(validation.errors, [])
  assert.deepEqual(after.midi, before.midi)
  assert.deepEqual(after.bar_map.bars, before.bar_map.bars)
  assert.deepEqual(await edit(expected, selectionEnd, from), result)
  return pages[0]
}

test('four eighth rests become one half rest before four unchanged beamed notes', async () => {
  const notes = "c'8 d'8 e'8 f'8"
  const page = await verify(common('r8 r8 r8 r8 ' + notes), common('r2 ' + notes), point(7), point(4))
  assert.deepEqual(page.anchors.filter(a => a.role === 'rest').map(a => a.a), ['n:melody.1:0'])
  assert.deepEqual(page.anchors.filter(a => a.role === 'note_head').map(a => a.a),
    [1, 2, 3, 4].map(n => 'n:melody.1:' + n + '/h0'))
  assert.ok(page.svg.includes('data-role="beam" data-a="n:melody.1:1/beam"'))
})

test('partial selections preserve both edges, the middle of the bar and the selected chord head', async () => {
  await verify(common('r8 r8 r8 r8 r8 r8 r8 r8'), common('r8 r8 r4 r4 r8 r8'),
    point(6), point(4), point(1))
  await verify(common("c'4 r8 r8 r8 r8 d'4"), common("c'4 r4 r4 d'4"), point(4), point(2), point(1))
  const start = "<c'-1 g'-5>4\\p\\< ", finish = " d'4\\f"
  await verify(common(start + 'r8. r16 r16 r8.' + finish), common(start + 'r4 r4' + finish),
    point(5), point(3), point(0, '1', 1))
  const spaced = common("r 2 \t c'2")
  assert.deepEqual(await edit(spaced, point(1)), { source: spaced, focus: point(), selectionEnd: point(1) })
})

test('compound, odd and explicitly grouped meters use the written beat boundaries', async () => {
  for (const [meter, before, after, end, last] of [
    ['6/8', "r8 r8 r8 c'4.", "r4. c'4.", 3, 1],
    ['9/8', "r8 r8 r8 r8 r8 r8 c'4.", "r4. r4. c'4.", 6, 2],
    ['5/8', "r8 r8 r8 c'4", "r4. c'4", 3, 1],
    ['7/8', "r8 r8 r8 r8 c'4.", "r4 r4 c'4.", 4, 2],
    ['3,2,2 7/8', "r8 r8 r8 r8 r8 c'4", "r4. r4 c'4", 5, 2],
    ['2,2,2 6/8', "r8 r8 r8 r8 c'4", "r4 r4 c'4", 4, 2],
    ['1,1,1,1 4/4', "r8 r8 r8 r8 c'2", "r4 r4 c'2", 4, 2],
    ['2/2', "r8r8r8r8c'2", "r2c'2", 4, 1],
  ]) await verify(score(meter, before), score(meter, after), point(end), point(last))
})

test('an all-rest measure uses its exact full rest, and a later change does not join bars or touch other staves', async () => {
  for (const [meter, before, after] of [
    ['4/4', 'r2 r2', 'R1'], ['6/8', 'r4. r4.', 'R2.'], ['5/4', 'r2. r2', 'R1*5/4'],
    ['8/4', 'r1 r1', 'R\\breve'], ['11/8', 'r1 r4.', 'R1*11/8'],
  ]) await verify(score(meter, before), score(meter, after), point(1), point())
  const changed = (...bars) => common(...bars).replace('\\melody.2 |', '\\time 5/4 \\melody.2 |')
  const source = changed("c'2 r8 r8 r8 r8", 'r2. r2', 'R1*5/4', "r8 r8 d'1")
  const result = changed("c'2 r2", 'R1*5/4', 'R1*5/4', "r4 d'1")
  await verify(source, result, point(2, '4'), point(1, '4'), point(1))
  const events = await listEvents(result)
  assert.deepEqual(events.filter(e => e.fullRest).map(e => e.durationTicks), [640, 640])
  const piano = emptyScore('piano', 'Duo').replaceAll('R1', 'r4 r4 r4 r4')
  const upper = { ...point(), stream: 'upper' }
  await verify(piano, piano.replace('r4 r4 r4 r4', 'R1'), { ...upper, index: 3 }, upper, upper)
})

test('the pickup is aligned to the following downbeat and keeps ordinary rests', async () => {
  const piece = music => common("c'1").replace('melody.1 =', 'melody.0 = { ' + music + ' }\r\nmelody.1 =')
    .replace('\\melody.1 |', '\\partial 2. \\melody.0 | \\melody.1 |')
  await verify(piece('r8 r8 r8 r8 r8 r8'), piece('r4 r2'), point(5, '0'), point(1, '0'), point(0, '0'))
})

test('marks, text, clefs, breaths and tuplets break rest runs without changing their source', async () => {
  for (const token of ['^"r8 r8"', '^\\markup { \\bold "G7" }', '\\fermata', '\\p', ' \\breathe']) {
    const piece = run => common('r8 r8' + token + ' ' + run + " c'2")
    await verify(piece('r8 r8'), piece('r4'), point(4), point(3))
  }
  await verify(common("r8 r8 \\clef bass r8 r8 c'2"), common("r4 \\clef bass r4 c'2"), point(4), point(2))
  const group = "\\tuplet 3/2 { r8 r8 c'8 }"
  await verify(common('r8 r8 ' + group + ' r8 r8 r8 r8'), common('r4 ' + group + ' r2'), point(8), point(4))
  const offGrid = common("r128. r128 r128. r32 r16 r8 c'2.")
  assert.equal((await edit(offGrid, point(1))).source, offGrid)
})

test('only the selected voice changes, including across bars with different first-voice counts', async () => {
  const piece = (a, b) => common(voices("c''1", a), voices("d''2 e''2", b))
  const source = piece("r8 r8 r8 r8 g2", 'r4 r4 r4 r4')
  const output = piece('r2 g2', 'r1')
  const page = await verify(source, output, point(5, '2'), point(2, '2'), point(1))
  assert.ok(page.anchors.some(a => a.role === 'rest' && a.a === 'n:melody.2:2'))
  await assert.rejects(edit(source, point(1, '2'), point(1)), /same voice/)
  const first = common(voices("r8 r8 r8 r8 c'2", 'r4 r4 r4 r4'))
  await verify(first, common(voices("r2 c'2", 'r4 r4 r4 r4')), point(4), point(1))
})

test('volta playback and the sung notes after an edited rest keep their exact timeline', async () => {
  const piece = music => common(music, "e'1")
    .replace('\\melody.1 | \\melody.2 |', '\\repeat volta 2 { \\melody.1 | \\melody.2 | }')
  await verify(piece("r8 r8 r8 r8 c'2"), piece("r2 c'2"), point(0, '2'), point(0, '2'))
  const lyrics = (await editScore(common("r8 r8 r8 r8 c'4 d'4"), {
    ...point(4), action: 'lyrics', verse: 1, text: 'Hel -- lo',
  })).source
  const page = await verify(lyrics, lyrics.replace("r8 r8 r8 r8 c'4", "r2 c'4"), point(5), point(2))
  assert.ok(page.anchors.some(a => a.a === 'l:0:1'))
})

test('hidden rests, ambiguous meter and inconsistent durations never yield a partial patch', async () => {
  await assert.rejects(edit(common('r8 r8 s4 r4 r4'), point(4)), { code: 'unsupported_edit' })
  const ambiguous = common("r8 r8 c'2.").replace('\\melody.1 |', '\\melody.1 | \\time 4/4 \\melody.1 |')
  await assert.rejects(edit(ambiguous, point(2)), /determine the meter/)
  await assert.rejects(edit(common('r2 r2', 'r8 r8'), point(1, '2')), /determine the meter/)
})
