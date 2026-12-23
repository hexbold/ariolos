'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const engine = require('../engine.cjs')
const { emptyScore } = require('../templates.cjs')
const { starter } = require('../operations.cjs')
const { listEvents, editScore } = require('../edit.cjs')

const target = { stream: 'melody', bar: '1', index: 0 }
const score = music => emptyScore('empty', 'Étude 🎵').replace('R1', music)
const edit = (source, change) => editScore(source, { ...target, ...change })

async function valid(source) {
  const result = await engine.check(source)
  assert.deepEqual(result.errors, [])
  assert.equal(result.engravable, true)
}

test('IDs, source lines and columns agree with engraved rest, note and chord anchors', async () => {
  const source = score('r4 c4^"🌱" \\clef bass <e! d>2').replaceAll('\n', '\r\n')
  const events = await listEvents(source)
  assert.deepEqual(events.map(e => e.pitches), [[], ['c'], ['e', 'd']])
  assert.deepEqual(events.map(e => e.clef), ['treble', 'treble', 'bass'])
  const anchors = (await engine.engrave(source)).pages[0].anchors
  for (const [i, event] of events.entries()) {
    assert.equal(event.index, i)
    const suffix = event.pitches.length ? '/h0' : ''
    const anchor = anchors.find(a => a.a === 'n:melody.1:' + i + suffix)
    assert.equal(event.line, anchor.line)
    assert.equal(event.col, anchor.col)
  }
  const { source: changed } = await edit(source, { index: 2, head: 1, action: 'pitch', pitch: "bf," })
  assert.equal(changed, source.replace('<e! d>', '<e! bf,>'))
  await valid(changed)
})

test('assembly key, clef changes, ottava and hands stay independent', async () => {
  const source = (await starter('Duo', 'example'))
    .replace("g'8 a'8", "\\clef alto g'8 a'8")
    .replace('\\upper.2 |', '\\key ef \\minor \\upper.2 |')
    .replace('\\lower.2 |', '\\key ef \\minor \\lower.2 |')
    .replace("g'4( e'8", "\\ottava #1 g'4( \\ottava #0 e'8")
  const events = await listEvents(source)
  const upper = events.filter(e => e.stream === 'upper' && e.bar === '2')
  assert.equal(upper[0].clef, null)
  assert.equal(upper[1].clef, 'alto')
  assert.deepEqual(upper[1].key, { type: 'key', mode: 'minor', tonic: { step: 'e', alter: -1 } })
  assert.equal(events.find(e => e.stream === 'lower' && e.bar === '2').clef, 'bass')
  const { source: changed } = await editScore(source, { stream: 'lower', bar: '2', index: 2, head: 1,
    action: 'transpose', semitones: 12 })
  assert.equal(changed, source.replace("<a c'>2", "<a c''>2"))
  await valid(changed)
})

test('step input splits a full rest and advances exactly through four beats', async () => {
  let source = score('R1')
  for (const [index, pitch] of ["c'", "d'", 'r', "f'"].entries()) {
    const { source: next, focus } = await edit(source, { index, action: 'input', pitch, duration: '4' })
    assert.deepEqual(focus, { ...target, index, head: 0 })
    if (index === 0) assert.equal(next, score("c'4 r4 r2"))
    if (index === 2) assert.equal(next, score("c'4 d'4 r4 r4"))
    await valid(next)
    source = next
  }
  assert.equal(source, score("c'4 d'4 r4 f'4"))
  const { source: same, focus } = await edit(source, { index: 2, action: 'input', pitch: 'r', duration: '4' })
  assert.equal(same, source)
  assert.equal(focus.index, 2)
  assert.notDeepEqual((await engine.playback(source)).midi, (await engine.playback(score('R1'))).midi)
})

test('dotted values borrow only adjacent plain rests, preserve marks and keep the bar length', async () => {
  let source = score("c'4\\p-. r4 r2")
  for (const [duration, expected] of [
    ['4.', "c'4.\\p-. r8 r2"], ['2..', "c'2..\\p-. r8"], ['1', "c'1\\p-."],
    ['8', "c'8\\p-. r8 r4 r2"],
  ]) {
    source = (await edit(source, { action: 'duration', duration })).source
    assert.equal(source, score(expected))
    await valid(source)
  }
  const breathed = await edit(score('c4 \\breathe d4 e2'), { action: 'duration', duration: '8' })
  assert.equal(breathed.source, score('c8 \\breathe r8 d4 e2'))
  await valid(breathed.source)
  for (const music of ['c4 d4 e2', 'c4 r4\\p r2', 'c4 r4 \\caesura r2', 'c4 \\clef bass r4 e2']) {
    await assert.rejects(edit(score(music), { action: 'duration', duration: '2' }), { code: 'unsupported_edit' })
  }
  await assert.rejects(edit(score('c1'), { action: 'duration', duration: '2..', index: 2 }), { code: 'unsupported_edit' })
  await assert.rejects(edit(score('c1'), { action: 'duration', duration: '1.' }), { code: 'unsupported_edit' })
})

test('chord add, replace, transpose and delete preserve the selected head and forced accidentals', async () => {
  let source = score("c'!2\\mp r2")
  const steps = [
    [{ action: 'add', pitch: "g'" }, "<c'! g'>2\\mp r2", 1],
    [{ action: 'add', pitch: "e'" }, "<c'! g' e'>2\\mp r2", 2],
    [{ action: 'input', head: 1, pitch: "b'", duration: '2' }, "<c'! b' e'>2\\mp r2", 1],
    [{ action: 'transpose', head: 1, semitones: 1 }, "<c'! c'' e'>2\\mp r2", 1],
    [{ action: 'transpose', head: 0, semitones: -1 }, "<b! c'' e'>2\\mp r2", 0],
    [{ action: 'delete', head: 1 }, "<b! e'>2\\mp r2", 1],
    [{ action: 'delete', head: 1 }, "b!2\\mp r2", 0],
    [{ action: 'delete' }, "r2\\mp r2", 0],
    [{ action: 'pitch', pitch: "g'" }, "g'2\\mp r2", 0],
  ]
  for (const [change, music, expectedHead] of steps) {
    const result = await edit(source, change)
    assert.equal(result.focus.head, expectedHead)
    assert.equal(result.source, score(music))
    await valid(result.source)
    source = result.source
  }
  assert.equal((await edit(score('<c e g>1'), { action: 'rest', head: 2 })).source, score('R1'))
})

test('change and remove marks without replacing lookalikes in quoted text or comments', async () => {
  const source = score('c4^"-. dolce"^>\\pp( d4) e2').replace('e2 }', 'e2 } % c4^>\\pp')
  const [first] = await listEvents(source)
  assert.equal(first.dynamic, 'pp')
  assert.equal(first.articulation, '->')
  const mf = await edit(source, { action: 'dynamic', value: 'mf' })
  assert.equal(mf.source, source.replace('\\pp(', '\\mf('))
  const staccato = await edit(mf.source, { action: 'articulation', value: '-.' })
  assert.equal(staccato.source, mf.source.replace('^>', '^.'))
  const clear = await edit(staccato.source, { action: 'dynamic', value: '' })
  const plain = await edit(clear.source, { action: 'articulation', value: '' })
  assert.equal(plain.source, source.replace('^>\\pp(', '('))
  await valid(plain.source)
  const accent = await edit(plain.source, { action: 'articulation', value: '->' })
  const forte = await edit(accent.source, { action: 'dynamic', value: 'f' })
  assert.equal(forte.source, plain.source.replace('c4^"', 'c4\\f->^"'))
  await valid(forte.source)
  await assert.rejects(edit(score('c1\\p\\f'), { action: 'dynamic', value: '' }), { code: 'unsupported_edit' })
  await assert.rejects(edit(score('c1-.->'), { action: 'articulation', value: '' }), { code: 'unsupported_edit' })
})

test('keep complex music out of the editable index and preserve later event numbers', async () => {
  for (const music of ['\\tuplet 3/2 { c8 d8 \\tuplet 3/2 { e16 f16 g16 } } f2.',
    '\\grace { <c e>8 } e1', '<< { d2 e2 } \\\\ { f2 } >>']) {
    // The gate refuses the last one: its second voice is too short.
    if (music.startsWith('<<')) assert.equal((await engine.check(score(music))).errors.length, 1)
    else await valid(score(music))
    assert.deepEqual(await listEvents(score(music)), [])
    await assert.rejects(edit(score(music), { action: 'delete' }), { code: 'unsupported_edit' })
  }
  const pitchedRest = score('c4\\rest d4 e2')
  assert.deepEqual((await listEvents(pitchedRest)).map(e => e.index), [1, 2])
  const jazz = emptyScore('jazz', 'Band')
  assert.deepEqual((await listEvents(jazz)).find(e => e.stream === 'drumPart').drums, [])
  await assert.rejects(edit(jazz, { action: 'pitch', stream: 'drumPart', pitch: 'c' }), { code: 'unsupported_edit' })
})

test('reject invalid addresses, values, duplicate chord pitches and aborted edits', async () => {
  const source = score('<c e>1')
  for (const change of [
    { action: 'input', pitch: "c'4 d'", duration: '4' }, { action: 'pitch', pitch: 'e' },
    { action: 'add', pitch: 'c' }, { action: 'duration', duration: '3' },
    { action: 'articulation', value: '-.\\f' }, { action: 'dynamic', value: 'p \\!' },
    { action: 'transpose', semitones: 2 }, { action: 'delete', head: 2 },
    { action: 'rest', index: -1 }, { action: 'rest', stream: 'other' }, { action: 'unknown' },
  ]) await assert.rejects(edit(source, change), { code: 'invalid_edit' })
  const signal = AbortSignal.abort()
  await assert.rejects(editScore(source, { ...target, action: 'delete' }, { signal }), { name: 'AbortError' })
})
