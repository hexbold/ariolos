'use strict'

const { test } = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const path = require('node:path')
const { templates, emptyScore } = require('../templates.cjs')
const { listEvents, editScore } = require('../edit.cjs')
const { withEngine, parseJSON } = require('../engine-process.cjs')
const { check, engrave, playback } = require('../engine.cjs')
const { tempoAt, tempoMap, editTempo } = require('../tempo.cjs')

const piano = emptyScore('piano', 'Tempo 🎵')
  .replace('lower.1 = { R1 }', "lower.1 = { c1 }\nupper.2 = { d'4 e'4 f'4 g'4 }\nlower.2 = { g1 }\nupper.3 = { e'1 }\nlower.3 = { a1 }")
  .replace('{ R1 }', "{ c'1 }").replace(/\\(upper|lower)\.1 \|/g, '\\$1.1 | \\$1.2 | \\$1.3 |')
const selected = { stream: 'lower', bar: '2', index: 0 }
const edit = (source, change) => editScore(source, { action: 'tempo', ...selected, ...change })
const add = (source, text) => source.replace('\\upper.2 |', '\\tempo ' + text + ' \\upper.2 |')
const allegro = { bpm: 120, unit: '4.', label: 'Allegro' }

test('a change from the lower staff is engraved and heard on the first beat of the selected measure', async () => {
  const { source, focus } = await edit(piano, allegro)
  assert.equal(source, add(piano, '"Allegro" 4. = 120'))
  assert.deepEqual(focus, { ...selected, head: 0 })
  assert.deepEqual((await check(source)).errors, [])
  for (const event of await listEvents(source)) {
    const expected = {
      1: { bpm: 96, unit: '4', label: '', explicit: true },
      2: { ...allegro, explicit: true },
      3: { bpm: 120, unit: '4.', label: '', explicit: false },
    }
    assert.deepEqual(event.tempo, expected[event.bar])
  }
  const { pages } = await engrave(source)
  assert.match(pages[0].svg, /data-role="tempo" data-a="m:2\/tempo" aria-label="Allegro"/)
  const { bar_map, midi } = await playback(source)
  const micros = Array.from(midi.toString('hex').matchAll(/ff5103([a-f0-9]{6})/g), m => parseInt(m[1], 16))
  assert.deepEqual(micros, [625000, 333333])
  assert.equal(bar_map.bars[1].seconds, 2.5)
  assert.ok(Math.abs(bar_map.bars[1].end_seconds - (2.5 + 4 / 3)) < 0.00001)
  assert.equal((await edit(source, { remove: true })).source, piano)
})

test('tempo commands coexist with key, time and clef changes in either order; quoted commands and comments stay literal', async () => {
  const original = piano.replace(/\\(upper|lower)\.2 \|/g, '\\key g \\major \\time 2/2 \\$1.2 |')
    .replace('\\upper.2 |', '\\clef alto % 🎵 \\tempo 8=70 \\upper.2 |\n  \\upper.2 |')
    .replace('\\upper.3 |', '\\tempo "Andante" 4=92 \\upper.3 |').replaceAll('\n', '\r\n')
  const label = 'Più "mosso" 50% 🎵 \\tempo 8=80 \\upper.2 |'
  const { source } = await edit(original, { unit: '2.', bpm: 89, label })
  assert.equal(source, original.replace('  \\upper.2 |', '  \\tempo ' + JSON.stringify(label) + ' 2. = 89 \\upper.2 |'))
  assert.deepEqual((await check(source)).errors, [])
  const events = await listEvents(source)
  assert.deepEqual(events.find(e => e.bar === '2').tempo, { label, unit: '2.', bpm: 89, explicit: true })
  assert.equal(events.at(-1).tempo.label, 'Andante')
  assert.equal((await edit(source, { remove: true })).source, original)
  const before = original.replace('\\key g', '\\tempo  "Vivo"  8..=140 \\key g')
  const replaced = await edit(before, { stream: 'upper', index: 2, bpm: 124, unit: '4' })
  assert.deepEqual(replaced.focus, { stream: 'upper', bar: '2', index: 2, head: 0 })
  assert.equal(replaced.source, before.replace('8..=140', '4=124'))
  const cleared = await edit(replaced.source, { bpm: 124, unit: '4', label: '' })
  assert.equal(cleared.source, replaced.source.replace('"Vivo"  ', ''))
  assert.deepEqual((await check(cleared.source)).errors, [])
  assert.equal((await edit(cleared.source, { remove: true })).source, original)
})

test('a pickup or initial rehearsal mark follows the first tempo; removing it restores the native default', async () => {
  const base = emptyScore('empty', 'Auftakt').replace(' \\tempo 4 = 96', '')
  const pickup = base.replace('melody.1 =', "melody.0 = { e'4 }\nmelody.1 =")
    .replace('4/4', '4/4 \\partial 4').replace('\\melody.1 |', '\\melody.0 | \\melody.1 |')
  for (const [original, bar, token] of [[pickup, '0', '\\partial'], [base.replace('4/4', '4/4 \\mark \\default'), '1', '\\mark']]) {
    const event = { stream: 'melody', bar }
    assert.deepEqual((await listEvents(original))[0].tempo, { unit: '4', bpm: 60, label: '', explicit: false })
    const { source } = await edit(original, { ...event, unit: '8..', bpm: 102 })
    assert.equal(source, original.replace(token, '\\tempo 8.. = 102 ' + token))
    assert.deepEqual((await check(source)).errors, [])
    assert.ok((await engrave(source)).pages[0].svg.includes('data-a="m:' + bar + '/tempo"'))
    assert.equal((await edit(source, { ...event, remove: true })).source, original)
  }
  const removed = await edit(piano, { bar: '1', remove: true })
  assert.equal(removed.source, piano.replace(' \\tempo 4 = 96', ''))
  assert.equal((await playback(removed.source)).bar_map.bars[0].end_seconds, 4)
  await assert.rejects(edit(piano, { remove: true }), { code: 'invalid_edit' })
})

test('all templates accept a local first tempo and preserve the rest of the source', async () => {
  for (const template of templates) {
    const original = template === 'example' ? await fs.readFile(path.join(__dirname, '../templates/score.ly'), 'utf8')
      : emptyScore(template, 'Tempo 🎵')
    const { stream } = (await listEvents(original)).at(-1)
    const { source } = await edit(original, { stream, bar: '1', ...allegro })
    assert.equal(source, original.replace(/\\tempo 4 = \d+/, '\\tempo "Allegro" 4. = 120'), template)
    assert.deepEqual((await check(source)).errors, [], template)
    assert.ok((await engrave(source)).pages.length, template)
  }
})

test('a global event index in a second voice retains the selected chord head', async () => {
  const original = piano.replace("d'4 e'4 f'4 g'4", "<< { d'2 e'2 } \\\\ { b4 a4 <g b>2 } >>")
  const address = { stream: 'upper', bar: '2', index: 4, head: 1 }
  const { source, focus } = await edit(original, { ...address, ...allegro })
  assert.deepEqual(focus, address)
  assert.equal(source, add(original, '"Allegro" 4. = 120'))
  assert.deepEqual((await check(source)).errors, [])
  await assert.rejects(edit(original, { ...address, ...allegro, head: 2 }), { code: 'invalid_edit' })
  await assert.rejects(edit(original, { ...address, ...allegro, index: 5 }), { code: 'invalid_edit' })
})

test('tempo in a volta follows each return to the common section and the written settings of each ending', async () => {
  const original = piano.replace(/\\(upper|lower)\.1 \| \\\1\.2 \| \\\1\.3 \|/g,
    '\\repeat volta 2 { \\$1.1 | } \\alternative { { \\$1.2 | } { \\$1.3 | } }')
    .replace('\\upper.2 |', '% 🎵 \\tempo 8=80 } { \\upper.2 |\n    \\mark \\default \\upper.2 |')
  const first = await edit(original, { label: 'Vivo', unit: '4', bpm: 120 })
  assert.deepEqual(first.focus, { ...selected, head: 0 })
  assert.equal(first.source, original.replace('\\default \\upper.2 |', '\\default \\tempo "Vivo" 4 = 120 \\upper.2 |'))
  const inherited = (await listEvents(first.source)).at(-1)
  assert.deepEqual(inherited.tempo, { label: '', unit: '4', bpm: 120, explicit: false })
  const order = async s => (await playback(s)).bar_map.bars.map(b => [b.n, b.end_seconds - b.seconds])
  assert.deepEqual(await order(first.source), [[1, 2.5], [2, 2], [1, 2.5], [3, 2]])
  const second = await edit(first.source, { bar: '3', label: 'Lento', unit: '4', bpm: 60 })
  assert.equal(second.source, first.source.replace('{ \\upper.3 |', '{ \\tempo "Lento" 4 = 60 \\upper.3 |'))
  assert.deepEqual((await check(second.source)).errors, [])
  const svg = (await engrave(second.source)).pages[0].svg
  for (const [bar, label] of [['2', 'Vivo'], ['3', 'Lento']])
    assert.ok(svg.includes('data-role="tempo" data-a="m:' + bar + '/tempo" aria-label="' + label + '"'))
  assert.deepEqual(await order(second.source), [[1, 2.5], [2, 2], [1, 2.5], [3, 4]])
  const { midi } = await playback(second.source)
  const micros = Array.from(midi.toString('hex').matchAll(/ff5103([a-f0-9]{6})/g), m => parseInt(m[1], 16))
  assert.deepEqual(micros, [625000, 500000, 625000, 1000000])
  const update = await edit(second.source, { bar: '1', unit: '4', bpm: 48 })
  assert.equal(update.source, second.source.replace('4 = 96', '4 = 48'))
  assert.deepEqual(await order(update.source), [[1, 5], [2, 2], [1, 5], [3, 4]])
  const undo = await edit(second.source, { bar: '3', remove: true })
  assert.equal(undo.source, first.source)
  assert.equal((await edit(undo.source, { remove: true })).source, original)
})

test('text-only marks, ranges, duplicates, mid-bar ranges and asymmetric repeats cannot be silently rewritten', async () => {
  for (const source of [
    add(piano, '"Andante"'), add(piano, '4=72-80'), add(piano, '4=80 \\tempo 4=80'),
    piano.replace("e'4", "\\tempo 4=88-94 e'4"),
    piano.replace('\\upper.1 |', '\\repeat volta 2 { \\upper.1 | }'),
  ]) {
    assert.ok((await listEvents(source)).every(event => !event.tempo))
    await assert.rejects(edit(source, allegro), { code: 'unsupported_edit' })
  }
  const incomplete = piano.replace('lower.2 = { g1 }\n', '')
  assert.ok((await listEvents(incomplete)).every(event => !event.tempo))
  await assert.rejects(edit(incomplete, allegro), { code: 'invalid_edit' })
})

test('tempoAt requires native locations and edits reject unsafe values before constructing a command', async () => {
  const { model, positions } = await withEngine(undefined, async ({ run }) =>
    parseJSON(await run(['score', 'parse', '--full'], Buffer.from(piano))))
  const chars = Array.from(piano)
  const locations = new Map(positions.map(([k, pos]) => [k, { at: chars.slice(0, pos).join('').length }]))
  const context = { source: piano, model, locations }
  assert.deepEqual(tempoAt({ ...context, bar: '2' }), { bpm: 96, unit: '4', label: '', explicit: false })
  assert.equal(tempoAt({ ...context, bar: '2', locations: new Map() }), null)
  assert.equal(tempoMap({ ...context, source: piano.replace('\\upper.2 |', '\\upper.1 |') }).size, 0)
  const apply = fields => editTempo({ ...context, change: { action: 'tempo', ...selected, ...allegro, ...fields } })
  for (const fields of [
    { bpm: 0 }, { bpm: 1.5 }, { bpm: '120' }, { bpm: 4294967296 }, { bpm: undefined }, { bpm: NaN },
    { unit: 4 }, { unit: '3' }, { unit: '4...' }, { unit: '4 = 72 \\tempo 8' }, { unit: null },
    { label: '\n' }, { label: null }, { label: 'a\0b' }, { label: '\ud800' }, { label: '\u202e' },
    { label: ' ' }, { label: '🎵'.repeat(161) }, { remove: 'yes' }, { remove: true },
  ]) assert.throws(() => apply(fields), { code: 'invalid_edit' })
})
