'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { parseJSON, withEngine } = require('../engine-process.cjs')
const { engrave, playback } = require('../engine.cjs')
const { starter } = require('../operations.cjs')
const { emptyScore } = require('../templates.cjs')
const { appendBar } = require('../append-bar.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { linearAssemblies } = require('../assembly.cjs')
const { keyChanges, editKeyChange } = require('../key-change.cjs')

const address = { action: 'keyChange', stream: 'lower', bar: '2', index: 2, head: 1 }
const initial = { key: 'c', mode: 'major' }
const flats = { key: 'bf', mode: 'major' }
const sharp = { key: 'fs', mode: 'minor' }
const example = () => starter('Etüde 🎼', 'example')
const apply = (snapshot, change) => editKeyChange({ ...snapshot, change: { ...address, ...change } })

async function parse(source) {
  const { model, positions } = await withEngine(undefined, async ({ run }) =>
    parseJSON(await run(['score', 'parse', '--full'], Buffer.from(source))))
  const chars = Array.from(source)
  const locations = new Map(positions.map(([p, n]) => [p, { at: chars.slice(0, n).join('').length }]))
  return { source, model, locations }
}

test('one local key across piano staves keeps all pitches, timing and the selected chord head', async () => {
  const source = await example()
  const before = await parse(source)
  const first = apply(before, flats)
  assert.deepEqual(first.focus, { stream: 'lower', bar: '2', index: 2, head: 1 })
  assert.equal(first.source, source.replaceAll(/\\(upper|lower)\.2/g, '\\key bf \\major $&'))
  const after = await parse(first.source)
  assert.deepEqual(after.model.measures, before.model.measures)
  assert.deepEqual([...keyChanges(after)], [['1', initial], ['2', flats]])
  const { pages } = await engrave(first.source)
  for (const staff of [0, 1]) {
    const markers = pages[0].svg.matchAll(/data-role="key_signature" data-a="m:2\/key@(\d+)"/g)
    assert.equal(Array.from(markers).filter(m => Number(m[1]) === staff).length, 2)
  }
  const { parseMidi } = await import('../renderer/player-midi.js')
  const notes = async s => parseMidi((await playback(s)).midi).notes.map(n => [n.key, n.time, n.end])
  assert.deepEqual(await notes(first.source), await notes(source))
  assert.equal(apply(after, flats).source, first.source)
  assert.equal(apply(after, { remove: true }).source, source)
})

test('existing keys keep their exact spacing, neighbouring settings and later changes', async () => {
  const source = (await example())
    .replaceAll(/\\(upper|lower)\.2/g, '\\key\tbf  \\major \\time 4/4 $&')
    .replace('\\upper.1 | ', '\\upper.1 | % 🎹 \\key c \\major \\upper.2 | }\n  \\tempo "poco \\\\key c \\\\major" 4 = 100 ')
    .replaceAll(/\\(upper|lower)\.4/g, '\\key d \\minor $&')
    .replaceAll('\n', '\r\n')
  const snapshot = await parse(source)
  const assemblies = linearAssemblies(snapshot)
  assert.deepEqual([...keyChanges({ source, model: snapshot.model, assemblies })], [
    ['1', initial], ['2', flats], ['4', { key: 'd', mode: 'minor' }],
  ])
  for (const [stream, rows] of assemblies) {
    assert.equal(source[rows[0].start - 1], '{')
    assert.equal(source[rows[1].start - 1], '|')
    assert.ok(source.startsWith('\\' + stream + '.2', rows[1].end))
    for (const row of rows) for (const item of row.items) {
      if (['key', 'tempo', 'time', 'clef'].includes(item.type))
        assert.ok(item.at >= row.start && item.at < row.end && source.startsWith('\\' + item.type, item.at))
    }
  }
  const result = apply(snapshot, sharp)
  assert.equal(result.source, source.replaceAll('\\key\tbf  \\major', '\\key\tfs  \\minor'))
  await engrave(result.source)
  const changed = await parse(result.source)
  assert.equal(apply(changed, { remove: true }).source, source.replaceAll('\\key\tbf  \\major ', ''))
  assert.equal(apply(changed, { ...flats, bar: '1' }).source, result.source.replaceAll('\\key c \\major \\time', '\\key bf \\major \\time'))
})

test('key, tempo and clef changes at the same bar remain independently editable', async () => {
  const source = await example()
  const point = { stream: 'upper', bar: '2', index: 0 }
  const edit = async (s, change) => (await editScore(s, { ...point, ...change })).source
  const tempo = await edit(source, { action: 'tempo', unit: '4', bpm: 104, label: 'Allegretto' })
  const both = await edit(tempo, { action: 'keyChange', ...flats })
  const three = await edit(both, { action: 'clef', value: 'alto' })
  await engrave(three)
  const events = await listEvents(three)
  const chord = events.find(e => e.stream === 'lower' && e.bar === '2' && e.index === 2)
  assert.equal(chord.canSetKey, true)
  assert.deepEqual(chord.keyChange, flats)
  assert.deepEqual(chord.tempo, { unit: '4', bpm: 104, label: 'Allegretto', explicit: true })
  const later = events.find(e => e.stream === 'upper' && e.bar === '3')
  assert.equal(later.keyChange, undefined)
  assert.deepEqual(later.key, { type: 'key', mode: 'major', tonic: { step: 'b', alter: -1 } })
  assert.equal(later.clef, 'alto')
  const noKey = await edit(three, { action: 'keyChange', remove: true })
  assert.equal(noKey, three.replaceAll('\\key bf \\major ', ''))
  const onlyClef = await edit(noKey, { action: 'tempo', remove: true })
  assert.equal(onlyClef, source.replace('\\upper.2', '\\clef alto \\upper.2'))
  assert.equal(await edit(onlyClef, { action: 'clef', value: '' }), source)
})

test('key changes in the repeated music and either ending keep both staves and the sounding notes in sync', async () => {
  const source = (await example()).replace(/\\(upper|lower)\.2 \| \\\1\.3 \| \\\1\.4 \|/g,
    '\\repeat volta 2 { \\$1.2 | } \\alternative { { \\$1.3 | } { \\$1.4 | } }')
    .replace('\\upper.3 |', '% 🎹 } \\key g \\major \\upper.3 |\n    \\tempo 4=88 \\upper.3 |')
  const before = await parse(source)
  assert.equal(linearAssemblies(before), null)
  const first = apply(before, flats)
  assert.deepEqual(first.focus, { stream: 'lower', bar: '2', index: 2, head: 1 })
  assert.equal(first.source, source.replaceAll(/\\(upper|lower)\.2 \|/g, '\\key bf \\major $&'))
  const second = apply(await parse(first.source), { ...sharp, bar: '3', index: 0, head: 0 })
  const third = apply(await parse(second.source), { key: 'g', mode: 'major', bar: '4', index: 0, head: 0 })
  assert.ok(third.source.includes('88 \\key fs \\minor \\upper.3 | } { \\key g \\major \\upper.4 |'))
  assert.ok(third.source.includes('{ \\key fs \\minor \\lower.3 | } { \\key g \\major \\lower.4 |'))
  const after = await parse(third.source)
  assert.deepEqual([...keyChanges(after)], [['1', initial], ['2', flats], ['3', sharp], ['4', { key: 'g', mode: 'major' }]])
  assert.deepEqual(after.model.measures, before.model.measures)
  const events = await listEvents(third.source)
  assert.ok(events.every(e => e.canSetKey))
  assert.ok(events.filter(e => e.bar === '3').every(e => e.keyChange.key === 'fs'))
  const svg = (await engrave(third.source)).pages.map(p => p.svg).join('')
  for (const bar of [2, 3, 4]) for (const staff of [0, 1])
    assert.ok(svg.includes('data-role="key_signature" data-a="m:' + bar + '/key@' + staff + '"'))
  const { parseMidi } = await import('../renderer/player-midi.js')
  const notes = async s => parseMidi((await playback(s)).midi).notes.map(n => [n.key, n.time, n.end])
  assert.deepEqual(await notes(third.source), await notes(source))
  let restored = third.source
  for (const bar of ['4', '3', '2'])
    restored = apply(await parse(restored), { bar, index: 0, head: 0, remove: true }).source
  assert.equal(restored, source)
})

test('all pitched parts in the jazz template change in sync while drum notation is untouched', async () => {
  const source = (await appendBar(emptyScore('jazz', 'Duo'), { action: 'append' })).source
  const point = { stream: 'tenorSax', index: 0, head: 0 }
  const result = apply(await parse(source), { ...point, ...sharp })
  assert.equal(result.source, source.replaceAll(/\\(?!drumPart)[A-Za-z]+\.2/g, '\\key fs \\minor $&'))
  assert.equal(result.source.match(/\\key fs \\minor/g).length, 5)
  const after = await parse(result.source)
  assert.deepEqual(keyChanges(after).get('2'), sharp)
  assert.equal(apply(after, { ...point, remove: true }).source, source)
  await engrave(result.source)
})

test('pickup key is editable and protected, following changes survive meter and tempo instructions', async () => {
  const source = emptyScore('empty', 'Auftakt')
    .replace('melody.1 = { R1 }', 'melody.0 = { r4 }\nmelody.1 = { R1 }\nmelody.2 = { R2. }')
    .replace('\\melody.1 |', '\\partial 4 \\melody.0 | \\melody.1 | \\time 3/4 \\tempo 4 = 88 \\melody.2 |')
  const point = { stream: 'melody', index: 0, head: 0 }
  const snapshot = await parse(source)
  assert.deepEqual([...keyChanges(snapshot)], [['0', initial]])
  assert.throws(() => apply(snapshot, { ...point, bar: '0', remove: true }), /initial key/)
  const edited = apply(snapshot, { ...point, ...flats, bar: '0' })
  assert.equal(edited.source, source.replace('\\key c', '\\key bf'))
  const local = apply(await parse(edited.source), { ...point, ...sharp })
  assert.equal(local.source, edited.source.replace('\\melody.2', '\\key fs \\minor \\melody.2'))
  await engrave(local.source)
})

test('multiple voices, tuplets and spacers retain the global event and head indices', async () => {
  const source = emptyScore('empty', 'Stimmen')
    .replace('R1', "<< { c''1 } \\\\ { s4 \\tuplet 3/2 { g8 <a c'>8 b8 } c'2 } >>")
  const selection = { stream: 'melody', bar: '1', index: 3, head: 1 }
  const snapshot = await parse(source)
  const result = apply(snapshot, { ...selection, ...flats })
  assert.deepEqual(result.focus, selection)
  assert.equal(result.source, source.replace('\\key c', '\\key bf'))
  assert.throws(() => apply(snapshot, { ...selection, ...flats, index: 1, head: 0 }), { code: 'invalid_edit' })
  await engrave(result.source)
})

test('unsafe references, conflicting key signatures and non-major/minor modes are protected', async () => {
  const source = await example()
  for (const music of [
    source.replace('\\key c \\major', '\\key f \\major'),
    source.replaceAll('\\key c \\major', '\\key d \\dorian'),
    source.replaceAll(/\\(upper|lower)\.2/g, '\\key f \\major \\key c \\minor $&'),
    source.replace('\\upper.2 |', '\\repeat volta 2 { \\upper.2 | }'),
    source.replace('\\upper.2', '\\key f \\major \\upper.2'),
  ]) {
    const snapshot = await parse(music)
    assert.equal(keyChanges(snapshot).size, 0)
    assert.throws(() => apply(snapshot, flats), { code: 'unsupported_edit' })
  }
  const original = await parse(source)
  assert.equal(linearAssemblies({ ...original, locations: new Map() }), null)
  for (const mismatch of [source.replace('\\upper.2', '\\upper.3'), source.replace('\\clef treble', '\\key c \\major')])
    assert.equal(linearAssemblies({ ...original, source: mismatch }), null)
})

test('malformed key changes and absent or invalid selections cannot alter source', async () => {
  const snapshot = await parse(await example())
  for (const params of [
    { key: 'gs', mode: 'major' }, { key: 'cf', mode: 'minor' }, { key: 'g \\major', mode: 'major' },
    { key: 'g', mode: 'constructor' }, { key: 'g' }, { remove: true }, { ...flats, remove: true },
    { ...flats, remove: 'false' }, { ...flats, action: 'key' }, { ...flats, bar: 2 }, { ...flats, bar: '9' },
    { ...flats, stream: 'missing' }, { ...flats, index: -1 }, { ...flats, index: 3 }, { ...flats, head: 2 },
  ]) assert.throws(() => apply(snapshot, params), { code: 'invalid_edit' })
})
