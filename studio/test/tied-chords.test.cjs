'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { check, engrave, playback } = require('../engine.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { emptyScore } = require('../templates.cjs')

const score = (...bars) => emptyScore('empty', 'Akkorde 🎼')
  .replace('melody.1 = { R1 }', bars.map((music, i) =>
    'melody.' + (i + 1) + ' = { ' + music + " } % <g' c' e'>2~ 🎵").join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
  .replaceAll('\n', '\r\n')
const voices = (one, two) => '<< { ' + one + ' } \\\\ { ' + two + ' } >>'
const address = (bar = '1', index = 0, head = 0) => ({ stream: 'melody', bar, index, head })
const edit = (source, change) => editScore(source, { ...address(), ...change })

// Check both sides of each musical assertion. A valid score can still
// sound wrong when adding a pitch already present in the following chord.
async function written(source, ids) {
  assert.deepEqual((await check(source)).errors, [])
  const { parseMidi } = await import('../renderer/player-midi.js')
  const [{ pages }, { midi, bar_map }] = await Promise.all([engrave(source), playback(source)])
  const arcs = pages.flatMap(p => p.anchors.filter(a => a.role === 'tie').map(a => a.a))
  assert.deepEqual(arcs.sort(), ids.map(id => 'n:melody.' + id).sort())
  return parseMidi(midi, bar_map).notes.map(n => [n.key, n.time, n.end])
}

test('adding a pitch defaults to one fragment and preserves the original attack', async () => {
  const source = score("c'2~ c'2")
  const start = await edit(source, { action: 'add', pitch: "e'" })
  assert.equal(start.source, score("<c'~ e'>2 c'2"))
  assert.deepEqual(start.focus, address('1', 0, 1))
  assert.deepEqual(await written(start.source, ['1:0/t0']), [[60, 0, 2.5], [64, 0, 1.25]])
  const end = await edit(source, { action: 'add', pitch: "e'", scope: 'local', index: 1 })
  assert.equal(end.source, score("c'2~ <c' e'>2"))
  assert.deepEqual(end.focus, address('1', 1, 1))
  assert.deepEqual(await written(end.source, ['1:0/t0']), [[60, 0, 2.5], [64, 1.25, 2.5]])
  assert.equal((await edit(end.source, { ...end.focus, action: 'delete' })).source, source)
  const directed = await edit(score("c'!2\\p^~ c'2"), { action: 'add', pitch: "e'" })
  assert.equal(directed.source, score("<c'!^~ e'>2\\p c'2"))
  await written(directed.source, ['1:0/t0'])
})

test('local add leaves the same pitch in the next chord free to attack again', async () => {
  const original = score("<g'^5 c'!_1 e'?-3>2\\p^\"~\"^~ <c' e' g' b'>2\\f")
  const result = await edit(original, { action: 'add', pitch: "b'", scope: 'local', head: 1 })
  assert.deepEqual(result.focus, address('1', 0, 3))
  assert.equal(result.source, score("<g'^5^~ c'!_1^~ e'?-3^~ b'>2\\p^\"~\" <c' e' g' b'>2\\f"))
  const [chord] = await listEvents(result.source)
  assert.equal(chord.tied, false)
  assert.deepEqual(chord.headMarks.map(m => m.tied), [true, true, true, false])
  assert.deepEqual(await written(result.source, ['1:0/t0', '1:0/t1', '1:0/t2']),
    [[60, 0, 2.5], [64, 0, 2.5], [67, 0, 2.5], [71, 0, 1.25], [71, 1.25, 2.5]])
})

test('a local deletion in the middle breaks only the selected pitch on each side', async () => {
  const original = score("<g'^5 c'!_1 e'?-3>4\\p^\"~\"^~\n <g' e' c'>4_~ <e' g' c'>2")
  const result = await edit(original, { action: 'delete', index: 1, head: 1 })
  assert.equal(result.source, score("<g'^5^~ c'!_1^~ e'?-3>4\\p^\"~\"\n <g' c'>4_~ <e' g' c'>2"))
  assert.deepEqual(result.focus, address('1', 1, 1))
  const arcs = ['1:0/t0', '1:0/t1', '1:1/t0', '1:1/t1']
  assert.deepEqual(await written(result.source, arcs),
    [[60, 0, 2.5], [64, 0, 0.625], [67, 0, 2.5], [64, 1.25, 2.5]])
  const again = await edit(result.source, { action: 'add', index: 1, pitch: "e'" })
  assert.equal(again.source, result.source.replace("<g' c'>4_~", "<g'_~ c'_~ e'>4"))
  assert.deepEqual(await written(again.source, arcs),
    [[60, 0, 2.5], [64, 0, 0.625], [67, 0, 2.5], [64, 0.625, 1.25], [64, 1.25, 2.5]])
})

test('existing partial ties remain independent of other heads and compact pitch names', async () => {
  const original = score("<c'_~ e' g'^~>2 <g' c' a'>2")
  const added = await edit(original, { action: 'add', pitch: "a'" })
  assert.equal(added.source, score("<c'_~ e' g'^~ a'>2 <g' c' a'>2"))
  const removed = await edit(added.source, { action: 'delete', index: 1, head: 0 })
  assert.equal(removed.source, score("<c'_~ e' g' a'>2 <c' a'>2"))
  assert.deepEqual(await written(removed.source, ['1:0/t0']),
    [[60, 0, 2.5], [64, 0, 1.25], [67, 0, 1.25], [69, 0, 1.25], [69, 1.25, 2.5]])
  const compact = await edit(score('<c~f>2 <c e>2'), { action: 'delete', index: 1 })
  assert.equal(compact.source, score('<c f>2 e2'))
  await written(compact.source, [])
})

test('deleting a single note or turning a chord into a rest clears only adjacent ties', async () => {
  for (const action of ['delete', 'rest']) {
    const result = await edit(score("c'4\\p~c'4_~ c'8~ c'8 d'4"), { action, index: 1 })
    assert.equal(result.source, score("c'4\\p r4 c'8~ c'8 d'4"))
    assert.deepEqual(result.focus, address('1', 1))
    assert.deepEqual(await written(result.source, ['1:2/t0']),
      [[60, 0, 0.625], [60, 1.25, 1.875], [62, 1.875, 2.5]])
  }
  const rest = await edit(score("<c'~ e' g'~>4 <g' c'>4~ <e' g' c'>2"),
    { action: 'rest', index: 1, head: 1 })
  assert.equal(rest.source, score("<c' e' g'>4 r4 <e' g' c'>2"))
  assert.deepEqual(rest.focus, address('1', 1))
  await written(rest.source, [])
})

test('collapsing a compact target chord keeps the preceding dynamic separate from the new note or rest', async () => {
  const source = score("<c' e'>2\\p~<e' c'>2")
  const single = await edit(source, { action: 'delete', index: 1, head: 1 })
  assert.equal(single.source, score("<c' e'~>2\\p e'2"))
  assert.deepEqual(await written(single.source, ['1:0/t1']), [[60, 0, 1.25], [64, 0, 2.5]])
  const rest = await edit(source, { action: 'rest', index: 1 })
  assert.equal(rest.source, score("<c' e'>2\\p r2"))
  assert.deepEqual(await written(rest.source, []), [[60, 0, 1.25], [64, 0, 1.25]])
  for (const index of [0, 1]) {
    const silent = await edit(source, { action: 'rest', scope: 'chain', index })
    assert.equal(silent.source, score('r2\\p r2'))
    assert.deepEqual(await written(silent.source, []), [])
  }
})

test('chain add and delete follow reordered pitches across bars and stop at the next attack', async () => {
  const original = score("<g'^5 c'!_1 e'?-3>2\\p^\"~\"^~ <e' g' c'>2_~", "<c' e' g'>2\\f <c' e' g'>2")
  const added = score("<g'^5 c'!_1 e'?-3 b'>2\\p^\"~\"^~ <e' g' c' b'>2_~", "<c' e' g' b'>2\\f <c' e' g'>2")
  for (const where of [address(), address('1', 1, 1), address('2', 0, 2)]) {
    const result = await edit(original, { ...where, action: 'add', scope: 'chain', pitch: "b'" })
    assert.equal(result.source, added)
    assert.deepEqual(result.focus, { ...where, head: 3 })
    assert.equal((await edit(result.source, { ...result.focus, action: 'delete', scope: 'chain' })).source, original)
    const removed = await edit(original, { ...where, action: 'delete', scope: 'chain' })
    assert.equal(removed.source, score("<c'!_1 e'?-3>2\\p^\"~\"^~ <e' c'>2_~", "<c' e'>2\\f <c' e' g'>2"))
    assert.deepEqual(removed.focus, { ...where, head: Math.min(where.head, 1) })
  }
  assert.deepEqual(await written(added, ['1:0/t0', '1:0/t1', '1:0/t2', '1:0/t3', '1:1/t0', '1:1/t1', '1:1/t2', '1:1/t3']),
    [[60, 0, 3.75], [64, 0, 3.75], [67, 0, 3.75], [71, 0, 3.75],
      [60, 3.75, 5], [64, 3.75, 5], [67, 3.75, 5]])
})

test('a single held pitch can gain and lose a whole parallel tone without losing its marks', async () => {
  const original = score("c'!4\\p^~ c'4_~ c'?2")
  const added = await edit(original, { action: 'add', scope: 'chain', index: 1, pitch: "g'" })
  assert.equal(added.source, score("<c'! g'>4\\p^~ <c' g'>4_~ <c'? g'>2"))
  assert.deepEqual(await written(added.source, ['1:0/t0', '1:0/t1', '1:1/t0', '1:1/t1']),
    [[60, 0, 2.5], [67, 0, 2.5]])
  const back = await edit(added.source, { ...added.focus, action: 'delete', scope: 'chain' })
  assert.deepEqual(back, { source: original, focus: address('1', 1) })
})

test('deleting the last pitch or resting a chain silences the entire duration without merging fragments', async () => {
  const expected = score("r4\\p r4 r4 d'4")
  for (const [music, action, head] of [
    ["c'4\\p^~ c'4_~ c'4 d'4", 'delete', 0],
    ["<g' c'>4\\p^~ <c' g'>4_~ <g' c'>4 d'4", 'rest', 1],
  ]) {
    const result = await edit(score(music), { action, scope: 'chain', index: 1, head })
    assert.deepEqual(result, { source: expected, focus: address('1', 1) })
  }
  assert.deepEqual(await written(expected, []), [[62, 1.875, 2.5]])
})

test('a second voice keeps its own ties through a triplet and a change of global event offset', async () => {
  const first = voices("c''2 e''2", "d2 <g c'>2~")
  const next = voices("e''1", "\\tuplet 3/2 { <c' g>8~ <g c'>8 d'8 } g2.")
  const original = score(first, next)
  const where = address('2', 1, 1)
  const chain = await edit(original, { ...where, action: 'add', scope: 'chain', pitch: "e'" })
  assert.equal(chain.source, score(voices("c''2 e''2", "d2 <g c' e'>2~"),
    voices("e''1", "\\tuplet 3/2 { <c' g e'>8~ <g c' e'>8 d'8 } g2.")))
  assert.deepEqual(chain.focus, { ...where, head: 2 })
  const notes = await written(chain.source, ['1:3/t0', '1:3/t1', '1:3/t2', '2:1/t0', '2:1/t1', '2:1/t2'])
  assert.deepEqual(notes.filter(n => n[0] === 64), [[64, 1.25, 35 / 12]])
  const local = await edit(original, { ...where, action: 'delete' })
  assert.equal(local.source, score(first.replace("c'>2~", "c'~>2"), next.replace("<c' g>", "c'")))
  assert.deepEqual(local.focus, address('2', 1))
  await written(local.source, ['1:3/t1', '2:1/t0'])
})

test('adding a held harmony preserves syllable positions and silencing a sung chain is blocked', async () => {
  const { source } = await edit(score("c'4~ c'4 d'2"), { action: 'lyrics', verse: 1, text: 'Wie-der' })
  const added = await edit(source, { action: 'add', pitch: "e'", scope: 'chain', index: 1 })
  assert.equal(added.source, source.replace("c'4~ c'4", "<c' e'>4~ <c' e'>4"))
  assert.deepEqual((await listEvents(added.source)).map(e => e.lyricIndex), [0, undefined, 1])
  await written(added.source, ['1:0/t0', '1:0/t1'])
  for (const action of ['delete', 'rest']) {
    await assert.rejects(edit(source, { action, scope: 'chain', index: 1 }), /shift the lyrics/)
    // The total number of lyric slots stays the same, but the first
    // syllable would otherwise move from the first to the second beat.
    await assert.rejects(edit(source, { action, scope: 'local', index: 0 }), /shift the lyrics/)
  }
})

test('chain changes refuse unequal chords, partial ties and ambiguous written or sounding pitches', async () => {
  for (const music of [
    "c'2~ <c' e'>2", "<c'~ g'>2 <g' c'>2", "<c'~ g'~>2 <c' g'>2",
    "<c'~ g'>2~ <g' c'>2", "<c' c'>2~ <c' c'>2", "<cs' df'>2~ <df' cs'>2", "c'2~~ c'2",
  ]) {
    for (const index of [0, 1]) {
      for (const change of [{ action: 'add', pitch: "a'" }, { action: 'delete' }])
        await assert.rejects(edit(score(music), { ...change, index, scope: 'chain' }), { code: 'unsupported_edit' }, music)
    }
  }
  for (const scope of ['local', 'chain']) {
    await assert.rejects(edit(score("c'2~ c'2"), { action: 'add', pitch: "c'", scope }), { code: 'invalid_edit' })
    await assert.rejects(edit(score("c'2~ c'2"), { action: 'add', pitch: 'bs', scope }), { code: 'unsupported_edit' })
  }
  for (const action of ['add', 'delete'])
    await assert.rejects(edit(score("c'2~ c'2"), { action, scope: 'other', pitch: "e'" }), { code: 'invalid_edit' })
  await assert.rejects(edit(score("c'2~ c'2"), { action: 'pitch', scope: 'local', pitch: "e'" }), { code: 'invalid_edit' })
})
