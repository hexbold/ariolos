'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { withEngine, parseJSON } = require('../engine-process.cjs')
const { engrave } = require('../engine.cjs')
const { emptyScore } = require('../templates.cjs')
const { readHead, setHeadFingering, toggleHeadTie } = require('../chord-heads.cjs')

const score = music => emptyScore('empty', 'Etüde 🎼')
  .replace('melody.1 =', "% <cs'!_3~ e'?-2 g'^5>4\\p\nmelody.1 =")
  .replace('R1', music).replaceAll('\n', '\r\n')

// Small, flat fixtures. Get head offsets from the native parser, including
// the UTF-16 adjustment for the title. No string searches for pitches.
async function events(source, measure = 0) {
  const { model, positions } = await withEngine(undefined, async ({ run }) =>
    parseJSON(await run(['score', 'parse', '--full'], Buffer.from(source))))
  const chars = Array.from(source)
  const offsets = new Map(positions.map(([p, n]) => [p, chars.slice(0, n).join('').length]))
  const { bars, label } = model.measures[measure]
  return bars.melody.items.map((item, index) => {
    const path = '/measures/' + measure + '/bars/melody/items/' + index
    const start = offsets.get(path)
    const notes = item.notes || (item.type === 'note' ? [item] : [])
    const pitches = notes.map(({ pitch: p }) =>
      p.step + (p.alter < 0 ? 'f' : 's').repeat(Math.abs(p.alter)) + "'".repeat(p.octave - 3))
    const tokens = (item.notes || []).map((note, i) =>
      readHead(source, offsets.get(path + '/notes/' + i), pitches[i], note))
    const end = item.notes ? source.indexOf('>', start) + 2 : start + 1
    const tied = !!item.post?.some(m => m.kind === 'tie')
    return { item, tokens, start, end, data: { stream: 'melody', bar: label, index, pitches, tied } }
  })
}

test('native /m slots count head digits before chord marks, /t slots name the exact head', async () => {
  const source = score("<cs'!_3~ e'?-2 g'^5>4-1\\p <b cs'>4 r2")
  const [{ tokens }] = await events(source)
  assert.deepEqual(tokens.map(t => [t.text, t.fingering, t.tied]), [
    ["cs'!_3~", '3', true], ["e'?-2", '2', false], ["g'^5", '5', false],
  ])
  const anchors = (await engrave(source)).pages[0].anchors
  for (const [slot, sign] of Object.entries({
    h0: "cs'!", h1: "e'?", h2: "g'", t0: '~', m0: '_3', m1: '-2', m2: '^5', m3: '-1', m4: '\\p',
  })) {
    const anchor = anchors.find(a => a.a === 'n:melody.1:0/' + slot)
    assert.ok(anchor, slot)
    assert.ok(source.split('\n')[anchor.line - 1].startsWith(sign, anchor.col), slot)
  }
})

test('one digit at a time preserves signs, direction, whitespace, comments and event-level markings', async () => {
  const music = "<cs'!_3~ e'? \t^ 2 g'~>4-3\\p <g' cs'>4 r2"
  const source = score(music)
  const [chord] = await events(source)
  const finger = (head, value) => setHeadFingering(source, chord, head, value)
  assert.equal(finger(1, '0'), score(music.replace('^ 2', '^ 0')))
  assert.equal(finger(0, '5'), score(music.replace('_3~', '_5~')))
  assert.equal(finger(0, ''), score(music.replace('_3~', '~')))
  assert.equal(finger(1, '2'), source)
  assert.equal(finger(2, ''), source)
  const result = finger(2, '4')
  assert.equal(result, score(music.replace("g'~", "g'~-4")))
  const [added] = await events(result)
  assert.equal(setHeadFingering(result, added, 2, ''), source)
  await engrave(result)
})

test('partial ties follow spelled pitch into reordered chords and single notes, retaining other ties', async () => {
  const music = "<c'-1 e'?_~^3 g'-5>4\\f <e' g'>4 r2"
  const source = score(music)
  const [chord, target] = await events(source)
  const result = toggleHeadTie(source, chord, 2, target)
  assert.equal(result, score(music.replace('-5>', '-5~>')))
  const anchors = (await engrave(result)).pages[0].anchors.filter(a => a.role === 'tie')
  assert.deepEqual(anchors.map(a => a.a).sort(), ['n:melody.1:0/t1', 'n:melody.1:0/t2'])
  const [both, next] = await events(result)
  assert.equal(toggleHeadTie(result, both, 2, next), source)
  assert.equal(toggleHeadTie(source, chord, 1, target), score(music.replace('_~', '')))

  const single = score("<cs'! e'>4 cs'?4 r2")
  const [from, to] = await events(single)
  const tied = toggleHeadTie(single, from, 0, to)
  assert.equal(tied, score("<cs'!~ e'>4 cs'?4 r2"))
  await engrave(tied)
})

test('a continuation into the next measure preserves both the assembly and the destination', async () => {
  const source = score("<g'-5 e' c'-1>1\\p")
    .replace('melody = {', "melody.2 = { <c' f'>1 }\r\nmelody = {")
    .replace('\\melody.1 |', '\\melody.1 | \\melody.2 |')
  const [chord] = await events(source)
  const [target] = await events(source, 1)
  const result = toggleHeadTie(source, chord, 2, target)
  assert.equal(result, source.replace("c'-1>", "c'-1~>"))
  assert.ok((await engrave(result)).pages[0].anchors.some(a => a.a === 'n:melody.1:0/t2'))
  for (const mismatch of [{ stream: 'other' }, { voice: 2 }, { index: 1 }]) {
    const wrong = { ...target, data: { ...target.data, ...mismatch } }
    assert.throws(() => toggleHeadTie(source, chord, 2, wrong), { code: 'unsupported_edit' })
  }
})

test('removing a sign cannot swallow a following F as a flat', async () => {
  for (const [pitch, sign] of [['c', '-1'], ['c', '~'], ['cs', '-1'], ['cf', '~']]) {
    const source = score('<' + pitch + sign + 'f>4 ' + pitch + '4 r2')
    const [chord, target] = await events(source)
    const result = sign === '~' ? toggleHeadTie(source, chord, 0, target) : setHeadFingering(source, chord, 0, '')
    assert.equal(result, score('<' + pitch + ' f>4 ' + pitch + '4 r2'))
    assert.deepEqual((await events(result))[0].data.pitches, [pitch, 'f'])
  }
})

test('partial ties require an unambiguous immediate match without a whole-chord tie', async () => {
  for (const music of [
    "<cs' e'>4 df'4 r2", "<cs' e'>4 cs''4 r2", "<cs' e'>4 r4 cs'2",
    "<cs' e'>4 <cs' cs'>4 r2", "<cs' cs'>4 cs'4 r2", "<cs' e'>4~ <cs' e'>4 r2",
  ]) {
    const source = score(music)
    const [chord, target, last] = await events(source)
    const tie = next => toggleHeadTie(source, chord, 0, next)
    assert.throws(() => tie(target), { code: 'unsupported_edit' })
    assert.throws(() => tie(last), { code: 'unsupported_edit' })
    assert.throws(() => tie(), { code: 'unsupported_edit' })
  }
})

test('unknown, repeated and unmatched signs cannot be edited by guessing', async () => {
  for (const sign of ['-1-2', '-6', '-01']) {
    assert.equal((await events(score("<c'" + sign + " e'>4 r2.")))[0].tokens[0], undefined)
  }
  const source = score("<c'-1 e'>4 r2.")
  const [chord, rest] = await events(source)
  const note = chord.item.notes[0]
  assert.equal(readHead("c'^1", 0, "c'", note), undefined)
  assert.equal(readHead("c'-1", 1, "c'", note), undefined)
  assert.equal(readHead("c'-1", 0, "c'", { ...note, post: [{ kind: 'text' }] }), undefined)
  for (const value of ['6', '00', 0, null, undefined])
    assert.throws(() => setHeadFingering(source, chord, 0, value), { code: 'invalid_edit' })
  assert.throws(() => setHeadFingering(source, chord, 2, '3'), { code: 'invalid_edit' })
  assert.throws(() => setHeadFingering(source, rest, 0, '3'), { code: 'invalid_edit' })
  assert.throws(() => setHeadFingering(source.replace("c'-1", "c'-2"), chord, 0, '3'), { code: 'unsupported_edit' })
})
