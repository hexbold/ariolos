'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const path = require('node:path')
const os = require('node:os')
const { check, engrave, playback } = require('../engine.cjs')
const { emptyScore } = require('../templates.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { applyEdit, previewEdit } = require('../session.cjs')
const { createProject, readScore, listHistory, readSnapshot } = require('../project.cjs')

function score(parts, template = 'piano') {
  const source = emptyScore(template, 'Étude 🎼')
  const lines = [...source.matchAll(/^([A-Za-z]+)\.1 = (.*)\{ R1 \}$/gm)]
  const labels = Array.from({ length: Math.max(...Object.values(parts).map(row => row.length)) }, (_, i) => i + 1)
  const cells = labels.flatMap(n => lines.map(([, stream, mode]) => stream + '.' + n + ' = ' + mode +
    '{ ' + (parts[stream]?.[n - 1] ?? 'R1') + ' } % 🎵 ' + stream + '.' + n + ' = { c1 }'))
  return source.replace(lines.map(row => row[0]).join('\n'), cells.join('\n'))
    .replace(/\\([A-Za-z]+)\.1 \|/g, (_, stream) => labels.map(n => '\\' + stream + '.' + n + ' |').join(' '))
    .replaceAll('\n', '\r\n')
}

const voices = (...rows) => '<< ' + rows.map(row => '{ ' + row + ' }').join(' \\\\ ') + ' >>'
const request = { action: 'staffRange', operation: 'place', streams: ['upper', 'lower'], bar: '1', endBar: '2', to: { bar: '3' } }
const apply = (source, fields) => editScore(source, { ...request, ...fields })
const clear = (source, fields) => apply(source, { operation: 'clear', to: undefined, ...fields })
async function render(source) {
  assert.deepEqual((await check(source)).errors, [])
  assert.ok((await engrave(source)).pages[0].anchors.length)
  return playback(source)
}

const upper = [
  voices("c'4-. d'4( e'4 f'4", '<d f>2 <d~ g>2'),
  voices("\\tuplet 3/2 { a8[ b8 c'8] } e'2.)^\"dolce{%} 🎵\"", '<d a>1'),
]
const lower = ['c2\\p(\\< d2', 'e2 f2)\\ff']
const source = score({ upper: [...upper, 'R1', 'r2 r2'], lower: [...lower, voices('r1', 'r1'), 'R1'] })

test('copy whole printed cells with parallel voices, nested groups, partial ties and cross-bar lines', async () => {
  const result = await apply(source)
  assert.equal(result.source, score({ upper: [...upper, ...upper], lower: [...lower, ...lower] }))
  assert.deepEqual(result.focus, { stream: 'upper', bar: '3', index: 0, head: 0 })
  assert.deepEqual(result.summary, { destinationEnd: '4' })
  const { midi, bar_map } = await render(result.source)
  assert.equal(bar_map.bars.length, 4)
  const { parseMidi } = await import('../renderer/player-midi.js')
  const notes = parseMidi(midi).notes.map(n => n.key)
  assert.deepEqual(notes.slice(0, notes.length / 2), notes.slice(notes.length / 2))
  const events = await listEvents(result.source)
  const line = events.find(e => e.stream === 'lower' && e.bar === '3' && e.index === 0)
  assert.deepEqual(line.slurEnd, { bar: '4', index: 1 })
  assert.deepEqual(line.hairpinEnd, line.slurEnd)
  assert.ok(events.some(e => e.bar === '3' && e.voice === 2 && e.headMarks[0].tied))
})

test('move and clear replace the entire voice structure with one full rest, preserving all other cells', async () => {
  const moved = await apply(source, { operation: 'move' })
  assert.equal(moved.source, score({ upper: ['R1', 'R1', ...upper], lower: ['R1', 'R1', ...lower] }))
  await render(moved.source)
  const result = await clear(source, { streams: ['upper'] })
  assert.equal(result.source, score({ upper: ['R1', 'R1', 'R1', 'r2 r2'], lower: [...lower, voices('r1', 'r1'), 'R1'] }))
  assert.deepEqual(result.focus, { stream: 'upper', bar: '1', index: 0, head: 0 })
  assert.deepEqual(result.summary, { destinationEnd: '2' })
  await render(result.source)
})

test('explicit replacement maps the requested staves in order, even at the same measure on disjoint staves', async () => {
  const parts = { violinOne: ["c''2 d''2"], violinTwo: ["e'4-1 f'4 g'2"], violaPart: [voices('c1', 'e1')], celloPart: ['r1\\p'] }
  const original = score(parts, 'quartet')
  const fields = { streams: ['violinOne', 'violinTwo'], endBar: undefined, to: { bar: '1', streams: ['celloPart', 'violaPart'] } }
  await assert.rejects(apply(original, fields), /contains music or markings/)
  const result = await apply(original, { ...fields, replace: true })
  assert.equal(result.source, score({ ...parts, violaPart: parts.violinTwo, celloPart: parts.violinOne }, 'quartet'))
  assert.deepEqual(result.focus, { stream: 'celloPart', bar: '1', index: 0, head: 0 })
  await render(result.source)
})

test('protect incoming, outgoing and spanning lines of either block, even in a second voice', async () => {
  for (const [left, right] of [
    ['c1~', 'c1'], ['<c~ e>1', '<c f>1'], ['c1(', 'e1)'], ['c1\\(', 'e1\\)'], ['c1\\<', 'e1\\f'],
    ['c1\\sustainOn', 'e1\\sustainOff'], ['c1\\startTrillSpan', 'e1\\stopTrillSpan'], ['c1\\glissando', 'd1'],
  ]) {
    const crossing = score({ upper: ['R1', 'R1', voices('r1', left), voices('r1', right)] })
    await assert.rejects(clear(crossing, { bar: '3', endBar: '3' }), /selection boundary/)
    await assert.rejects(clear(crossing, { bar: '4', endBar: '4' }), /selection boundary/)
    await assert.rejects(apply(crossing, { endBar: '1', replace: true }), /selection boundary/)
  }
  const middle = score({ upper: ['c1(', 'd1', 'e1)'] })
  await assert.rejects(clear(middle, { bar: '2', endBar: '2' }), /selection boundary/)
})

test('leave adjacent comments, assembly changes and repeat instructions at their original positions', async () => {
  const music = [' c1 ', 'R1', '\t R1 ', 'R1']
  const original = score({ upper: music }).replace('upper.1 =', '% adjacent 🎵 { R1 }\r\nupper.1 =')
    .replace('upper.3 =', '% keep 🎵\r\nupper.3 =')
    .replace('\\upper.3 |', '\\clef bass \\tempo 4 = 72 \\upper.3 |')
    .replaceAll(/\\(upper|lower)\.3 \|/g, '\\key f \\major \\$1.3 |')
  const result = await apply(original, { operation: 'move', streams: ['upper'] })
  assert.equal(result.source, original.replace('  c1  }', '  R1  }').replace('\t R1  }', '\t c1  }'))
  await render(result.source)
  const volta = await editScore(source, { action: 'repeat', stream: 'upper', bar: '3', index: 0, count: 2, end: '4' })
  const copied = await apply(volta.source)
  assert.equal(copied.source.slice(copied.source.indexOf('upper = {')), volta.source.slice(volta.source.indexOf('upper = {')))
  assert.deepEqual((await render(copied.source)).bar_map.bars.map(b => b.n), [1, 2, 3, 4, 3, 4])
  const cut = await editScore(source, { action: 'repeat', stream: 'upper', bar: '3', index: 0, count: 2, end: '3' })
  await assert.rejects(apply(cut.source), /repeat boundary/)
})

test('use the actual length of a pickup and irregular meters, and refuse unequal measure lengths', async () => {
  const mixed = score({ upper: ["c'1", "d'1 e'4"], lower: ['d1', 'R1*5/4'] })
    .replaceAll(/\\(upper|lower)\.2 \|/g, '\\time 5/4 \\$1.2 |')
  await assert.rejects(apply(mixed, { endBar: '1', to: { bar: '2' }, replace: true }), /same length/)
  const silent = await clear(mixed, { bar: '2' })
  assert.equal(silent.source, mixed.replace("d'1 e'4", 'R1*5/4'))
  await render(silent.source)
  const pickup = emptyScore('empty', 'Pickup').replace('melody.1 =', "melody.0 = { c'8 }\nmelody.1 =")
    .replace('\\melody.1 |', '\\partial 8 \\melody.0 | \\melody.1 |')
  const result = await clear(pickup, { bar: '0', streams: ['melody'], endBar: '0' })
  assert.equal(result.source, pickup.replace("c'8", 'R8'))
  await render(result.source)
})

test('reject interior comments, structured changes, lyrics, overlaps, invalid names and insufficient space', async () => {
  for (const music of ['c2 % preserve\n d2', 'c2 \\clef bass d2', 'c2 \\ottava #1 d2 \\ottava #0']) {
    const original = score({ upper: ['R1', 'R1', music, 'R1'] })
    await assert.rejects(apply(original, { replace: true }), /comments and changes/)
    await assert.rejects(clear(original, { bar: '3', endBar: '4' }), /comments and changes/)
  }
  const singing = await editScore(emptyScore('empty', 'Lied').replace('R1', "c'4 d'4 e'4 f'4"), {
    action: 'lyrics', stream: 'melody', bar: '1', index: 0, verse: 1, text: 'Gu-ten Mor-gen',
  })
  await assert.rejects(clear(singing.source, { streams: ['melody'], endBar: '1' }), /lyrics/)
  await assert.rejects(apply(source, { to: { bar: '2' }, replace: true }), /overlap/)
  await assert.rejects(apply(source, { to: { bar: '4' } }), /Add bars/)
  for (const fields of [
    { streams: [] }, { streams: ['upper', 'upper'] }, { streams: ['unknown'] }, { bar: '3' }, { endBar: '99' },
    { to: { bar: '3', streams: ['upper'] } }, { to: { bar: '3', streams: ['lower', 'lower'] } }, { replace: 'yes' },
  ]) await assert.rejects(apply(source, fields), { code: 'invalid_edit' })
})

test('voice maps are explicit one-to-one selections and never degrade to an all-staff edit', async () => {
  const valid = { from: 2, to: 1 }
  for (const voices of [true, null, {}, [], [null], ['2'], [2], [{ from: 2 }], [{ from: 0, to: 1 }],
    [{ from: '1', to: 2 }], [{ from: 3, to: 5 }], [{ from: 1, to: 1.5 }], [valid, { from: 2, to: 3 }],
    [valid, { from: 1, to: 1 }], [valid, valid], Array(2)]) {
    await assert.rejects(apply(source, { voices, replace: true }), { code: 'invalid_edit' })
  }
  await assert.rejects(clear(source, { voices: [valid] }), { code: 'invalid_edit' })
  const overlap = { to: { bar: '2' }, voices: [valid, { from: 1, to: 3 }] }
  for (const operation of ['place', 'move', 'exchange'])
    await assert.rejects(apply(source, { ...overlap, operation }), /overlap/)
})

test('mapped edits keep full-bar duration, notation and drum boundaries under explicit replacement', async () => {
  const fields = { streams: ['upper'], endBar: '1', to: { bar: '2' }, voices: [{ from: 1, to: 2 }], replace: true }
  const trip = score({ upper: ['c1', 'e2 f4'] }).replaceAll(/\\(upper|lower)\.2 \|/g, '\\time 3/4 \\$1.2 |')
    .replace('lower.2 = { R1 }', 'lower.2 = { R2. }')
  await assert.rejects(apply(trip, fields), /same length/)
  for (const music of ['e2 % keep me\n f2', 'e2 \\tempo 4=89 f2', 'e2 \\clef bass f2']) {
    await assert.rejects(apply(score({ upper: ['c1', music] }), fields), /comments and changes/)
  }
  const drum = score({ drumPart: ['bd4 sn4 hh4 hh4', 'R1'] }, 'jazz')
  await assert.rejects(apply(drum, { ...fields, streams: ['drumPart'] }), /pitched staves/)
  const opening = score({ upper: [voices('c1(', 'g1'), voices('d1)', 'g1')] })
  await assert.rejects(apply(opening, fields), /selection boundary/)
})

test('an untouched simultaneous slur can cross both edges, staff-wide hairpins and pedal remain protected', async () => {
  const fields = { streams: ['upper'], bar: '2', endBar: '2', to: { bar: '3' }, voices: [{ from: 2, to: 2 }] }
  const lines = second => score({ upper: [voices('c1(', 'e1'), voices('d1)', 'g1'),
    voices('a1(', second), voices('b1)', 'f1')] })
  const before = lines('r1')
  const result = await apply(before, fields)
  assert.equal(result.source, lines('g1'))
  assert.deepEqual(result.focus, { stream: 'upper', bar: '3', index: 1, head: 0 })
  const events = await listEvents(result.source)
  for (const n of [1, 3]) {
    const opening = events.find(e => e.stream === 'upper' && e.bar === String(n) && e.index === 0)
    assert.deepEqual(opening.slurEnd, { bar: String(n + 1), index: 0 })
  }
  await render(result.source)
  for (const [open, close] of [['\\<', '\\f'], ['\\sustainOn', '\\sustainOff']]) {
    const shared = before.replace('a1(', 'a1' + open).replace('b1)', 'b1' + close)
    await assert.rejects(apply(shared, fields), /selection boundary/)
  }
  for (const [from, to] of [[1, 2], [2, 1]]) {
    await assert.rejects(apply(before, { ...fields, voices: [{ from, to }], replace: true }), /selection boundary/)
  }
})

test('drum kit music keeps its own mode and cannot be placed on a pitched staff', async () => {
  const original = score({ drumPart: ['bd4 sn4 hh4 hh4', 'R1'] }, 'jazz')
  const fields = { streams: ['drumPart'], endBar: '1', to: { bar: '2' } }
  const copied = await apply(original, fields)
  assert.equal(copied.source, score({ drumPart: ['bd4 sn4 hh4 hh4', 'bd4 sn4 hh4 hh4'] }, 'jazz'))
  await render(copied.source)
  await assert.rejects(apply(original, { ...fields, to: { bar: '2', streams: ['upper'] } }), /percussion/)
})

test('a sung staff is read-only for block edits, while independent accompaniment retains every verse', async () => {
  const music = score({ violinOne: ["c'4 d'4 e'4 f'4", 'R1'], violinTwo: ["g'1"] }, 'quartet')
    .replace('\\new StaffGroup <<', '<<')
  const sing = { action: 'lyrics', stream: 'violinOne', bar: '1', index: 0 }
  const first = await editScore(music, { ...sing, verse: 1, text: 'Gu-ten Mor-gen' })
  const second = await editScore(first.source, { ...sing, verse: 2, text: 'Schö-ne Tö-ne' })
  const copy = { streams: ['violinOne'], endBar: '1', to: { bar: '2', streams: ['violinTwo'] } }
  const result = await apply(second.source, copy)
  assert.equal(result.source, second.source.replace('violinTwo.2 = { R1 }', "violinTwo.2 = { c'4 d'4 e'4 f'4 }"))
  assert.equal((await listEvents(result.source)).find(e => e.lyrics).lyrics.verses.length, 2)
  await render(result.source)
  await assert.rejects(apply(second.source, { ...copy, operation: 'move' }), /lyrics/)
  const to = { bar: '1', streams: ['violinOne'] }
  await assert.rejects(apply(second.source, { ...copy, streams: ['violinTwo'], to, replace: true }), /lyrics/)
  await assert.rejects(clear(second.source, { streams: ['violinOne', 'violinTwo'] }), /lyrics/)
})

test('one guarded move writes both staves as a single previewed revision and rejects a stale retry', async t => {
  const dir = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-staff-block-')))
  t.after(() => fs.rm(dir, { recursive: true, force: true }))
  const doc = await createProject(path.join(dir, 'Block'), source)
  const change = { ...request, operation: 'move' }
  const draft = await previewEdit(doc.source, change)
  assert.deepEqual(await listHistory(doc.directory), [])
  assert.equal((await readScore(doc.directory)).hash, doc.hash)
  const saved = await applyEdit(doc.directory, doc.hash, change)
  assert.deepEqual(saved.focus, draft.focus)
  assert.equal((await readScore(doc.directory)).source, draft.source)
  const history = await listHistory(doc.directory)
  assert.equal(history.length, 2)
  assert.equal(await readSnapshot(doc.directory, history[0].id), draft.source)
  assert.equal(await readSnapshot(doc.directory, history[1].id), source)
  await assert.rejects(applyEdit(doc.directory, doc.hash, change), /score changed/)
  assert.deepEqual(await listHistory(doc.directory), history)
})
