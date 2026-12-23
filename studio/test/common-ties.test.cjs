'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { check, engrave, playback } = require('../engine.cjs')
const { emptyScore } = require('../templates.cjs')
const { parse, eventsInBar, editScore, listEvents } = require('../edit.cjs')
const { partialPatches } = require('../common-ties.cjs')

const score = (...bars) => emptyScore('empty', 'Akkorde 🎼')
  .replace('melody.1 = { R1 }', bars.map((music, i) =>
    'melody.' + (i + 1) + ' = { ' + music + " } % <g'~ c'~ e'>4 🎵").join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' ')).replaceAll('\n', '\r\n')
const voices = (...parts) => '<< ' + parts.map(music => '{ ' + music + ' }').join(' \\\\ ') + ' >>'
const address = { stream: 'melody', bar: '1', index: 0, head: 0 }
const edit = (source, fields) => editScore(source, { ...address, action: 'commonTies', ...fields })
const through = (bar, index) => ({ end: { bar, index } })

async function written(source, ids) {
  assert.deepEqual((await check(source)).errors, [])
  const { pages } = await engrave(source)
  const ties = pages.flatMap(page => page.anchors.filter(a => a.role === 'tie').map(a => a.a)).sort()
  assert.deepEqual(ties, ids.map(id => 'n:melody.' + id).sort())
  const { parseMidi } = await import('../renderer/player-midi.js')
  const { midi, bar_map } = await playback(source)
  return parseMidi(midi, bar_map).notes.map(n => [n.key, n.time, n.end])
}

test('one pair ties only its common pitches in source order, preserving direction, fingering and accidentals', async () => {
  const source = score("<g'^5 c'!_1 e'?-3>2\\p^\"~\" <c' f' g'>2")
  const result = await edit(source, { head: 2 })
  assert.deepEqual(result.focus, { ...address, head: 2 })
  assert.equal(result.source, score("<g'^5~ c'!_1~ e'?-3>2\\p^\"~\" <c' f' g'>2"))
  assert.deepEqual((await listEvents(result.source))[0].headMarks.map(h => h.tied), [true, true, false])
  assert.deepEqual(await written(result.source, ['1:0/t0', '1:0/t1']),
    [[60, 0, 2.5], [64, 0, 1.25], [67, 0, 2.5], [65, 1.25, 2.5]])
  assert.equal((await edit(result.source)).source, source)
})

test('a respelled pitch is struck again while its unchanged neighbour stays tied', async () => {
  const { source } = await edit(score("<cs' f'>2 <df' f'>2"))
  assert.equal(source, score("<cs' f'~>2 <df' f'>2"))
  assert.deepEqual(await written(source, ['1:0/t1']), [[61, 0, 1.25], [65, 0, 2.5], [61, 1.25, 2.5]])
})

test('complete a partially tied passage without moving existing signs, then clear the ties inside it', async () => {
  const original = score("<g' c'_~ e'>4 <e' c' a'>4~ <a' c' e'>4 c'4")
  const phrase = through('1', 3)
  const { source } = await edit(original, phrase)
  assert.equal(source, score("<g' c'_~ e'~>4 <e' c' a'>4~ <a' c'~ e'>4 c'4"))
  assert.deepEqual(await written(source, ['1:0/t1', '1:0/t2', '1:1/t0', '1:1/t1', '1:1/t2', '1:2/t1']),
    [[60, 0, 2.5], [64, 0, 1.875], [67, 0, 0.625], [69, 0.625, 1.875]])
  const cleared = await edit(source, phrase)
  assert.equal(cleared.source, score("<g' c' e'>4 <e' c' a'>4 <a' c' e'>4 c'4"))
  await written(cleared.source, [])
})

test('an individual printed arc of a whole-chord tie leaves directional ties on all other heads', async () => {
  for (const sign of ['~', '^~', '_~', '-~', '^ ~', '_\t~']) {
    const source = score("<g'^5 c'!_1 e'?-3>2\\p^\"~\"" + sign + " <c' e' g'>2")
    await written(source, ['1:0/t0', '1:0/t1', '1:0/t2'])
    const result = await edit(source, { action: 'headTie', head: 1 })
    assert.deepEqual(result.focus, { ...address, head: 1 })
    assert.equal(result.source, score("<g'^5" + sign + " c'!_1 e'?-3" + sign + ">2\\p^\"~\" <c' e' g'>2"))
    assert.deepEqual(await written(result.source, ['1:0/t0', '1:0/t2']),
      [[60, 0, 1.25], [64, 0, 2.5], [67, 0, 2.5], [60, 1.25, 2.5]])
  }
})

test('partial patches refer to the unchanged head offsets when adding a new tone or removing the only target', async () => {
  async function patches(music, head) {
    const source = score(music)
    const { model, locations } = await parse(source)
    const [event] = eventsInBar(source, locations, model.measures[0], 'melody', 0, {})
    const begin = source.indexOf(music)
    const marks = () => {
      const start = event.end
      assert.equal(source[start], '~')
      return { start, end: start + 1, token: '~' }
    }
    return partialPatches({ source, event, head, marks, separateCommand: () => '' })
      .map(({ start, end, text }) => [start - begin, end - begin, text]).sort((a, b) => a[0] - b[0])
  }
  assert.deepEqual(await patches("<c' e'>2~ <c' e'>2", -1), [[3, 3, '~'], [6, 6, '~'], [8, 9, '']])
  assert.deepEqual(await patches("c'2~ c'2", 0), [[3, 4, '']])
  assert.deepEqual(await patches("c'2~ c'2", -1), [])
  await assert.rejects(patches("<c' c'>2~ c'2", 0), /matching pitch/)
})

test('a range can include rests and unrelated pitches but never bridges a gap or touches a tie beyond the end', async () => {
  const source = score("c'4~ c'4 d'4 r4", "<d' e'>4 e'4 <e' f'>2~", "<e' f'>1")
  const phrase = { index: 1, ...through('2', 2) }
  const result = await edit(source, phrase)
  assert.equal(result.source, score("c'4~ c'4 d'4 r4", "<d' e'~>4 e'4~ <e' f'>2~", "<e' f'>1"))
  await written(result.source, ['1:0/t0', '2:0/t1', '2:1/t0', '2:2/t0', '2:2/t1'])
  assert.equal((await edit(result.source, phrase)).source, source)
  await assert.rejects(edit(source, { index: 2 }), /No common pitches/)
})

test('the next chord can be across a barline, including in a second voice with different offsets and tuplets', async () => {
  const one = voices("c''2 e''2", "d2 <g c'>2")
  const two = voices("e''1", "\\tuplet 3/2 { <c' e'>8 c'8 d'8 } g2.", 'r1')
  const source = score(one, two)
  const start = { ...address, index: 3, head: 1 }
  const next = await edit(source, start)
  assert.equal(next.source, score(one.replace("g c'>", "g c'~>"), two))
  assert.deepEqual(next.focus, start)
  const request = { ...start, ...through('2', 2) }
  const result = await edit(next.source, request)
  assert.equal(result.source, score(one.replace("g c'>", "g c'~>"), two.replace("<c' e'>", "<c'~ e'>")))
  assert.deepEqual(result.focus, start)
  await written(result.source, ['1:3/t1', '2:1/t0'])
  assert.equal((await edit(result.source, request)).source, source)
  await assert.rejects(edit(source, { ...start, ...through('2', 0) }), /same voice/)
})

test('removing a tie between compact tokens cannot change an accidental or a dynamic', async () => {
  for (const [music, cleared] of [["c'2\\p~c'2", "c'2\\p c'2"], ['<c~f>2 <c e>2', '<c f>2 <c e>2']]) {
    const result = await edit(score(music))
    assert.equal(result.source, score(cleared))
    await written(result.source, [])
  }
})

test('unsafe pitch matches, mixed tie syntax, grace targets and unsupported events block the complete edit', async () => {
  for (const music of [
    "cs'2 df'2", "c'2 c''2", "c'2 r2", "r2 c'2", "c'1", "c'2 <c' c'>2", "<c' c'>2 c'2",
    "<cs' df'>2 cs'2", "<c' e'>2 <c' bs e'>2", "c'2~~ c'2", "<c'~ e'>2~ <c' e'>2",
    "<c' e'>2\\laissezVibrer <c' f'>2", "c'2 \\grace { d'8 } c'2", "c'4 s4 c'2", "c'2 <c'-6 g'>2",
  ]) await assert.rejects(edit(score(music)), { code: 'unsupported_edit' }, music)
  await assert.rejects(edit(score("c'4 c'4 <c' c'>2"), through('1', 2)), /matching pitch/)
  for (const bars of [["c'1", voices("c'1", 'r1')], [voices("c'1", 'r1'), "c'1"]])
    await assert.rejects(edit(score(...bars)), /same voice/)
})

test('endpoints are inclusive, ordered and confined to a single voice', async () => {
  const source = score("c'4 c'4 c'2")
  for (const end of [null, {}, { bar: '1', index: 2, stream: 'other' }, { bar: '1', index: 0 },
    { bar: '1', index: 1 }, { bar: '1', index: 3 }, { bar: '1', index: 1.5 }, { bar: '2', index: 0 }])
    await assert.rejects(edit(source, { index: 1, end }), { code: 'invalid_edit' })
})

test('repeat jumps and assigned lyric syllables are protected just as for one ordinary tie', async () => {
  const repeat = score("c'1", "c'1").replace('\\melody.1 |', '\\repeat volta 2 { \\melody.1 | }')
  await assert.rejects(edit(repeat), /repeat boundary/)
  const verse = await edit(score("c'2 c'2"), { action: 'lyrics', verse: 1, text: 'Wie-der' })
  await assert.rejects(edit(verse.source), /shift the lyrics/)
})

test('restoring the final plain tie makes the entire chord editable again, preserving directed ties', async () => {
  const full = score("<g' c' e'>2~ <c' e' g'>2")
  const partial = score("<g'~ c' e'~>2 <c' e' g'>2")
  const restored = await edit(partial)
  assert.equal(restored.source, full)
  assert.equal((await edit(partial, { action: 'headTie', head: 1 })).source, full)
  const shorter = await edit(restored.source, { action: 'tiedDuration', duration: '2', index: 1 })
  assert.equal(shorter.source, score("<g' c' e'>2 r2"))
  await written(shorter.source, [])
  const directed = partial.replace("g'~", "g'^~")
  assert.equal((await edit(directed)).source, directed.replace("c' ", "c'~ "))
  for (const action of ['tie', 'headTie', 'tiedDuration']) {
    await assert.rejects(edit(score("<cs' df'>2 <cs' df'>2"), { action, duration: '4' }), { code: 'unsupported_edit' })
  }
})
