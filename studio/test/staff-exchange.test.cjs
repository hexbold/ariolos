'use strict'

const { test } = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { emptyScore } = require('../templates.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { previewEdit, applyEdit } = require('../session.cjs')
const { createProject, listHistory, readSnapshot, readScore } = require('../project.cjs')
const { playback } = require('../engine.cjs')
const { parseMidi } = require('../renderer/player-midi.js')

function score(parts, template = 'piano') {
  const source = emptyScore(template, 'Échange 🎼')
  const defs = [...source.matchAll(/^([A-Za-z]+)\.1 = (.*)\{ R1 \}$/gm)]
  const bars = Array.from({ length: Math.max(...Object.values(parts).map(row => row.length)) }, (_, i) => i + 1)
  const cells = bars.flatMap(n => defs.map(([, stream, mode]) => {
    const name = stream + '.' + n
    const gap = n % 2 ? '\t' : '  '
    return name + ' = ' + mode + '{' + gap + (parts[stream]?.[n - 1] ?? 'R1') + gap +
      '} % 🎶 ' + name + ' = { c1 }'
  }))
  return source.replace(defs.map(row => row[0]).join('\n'), cells.join('\n'))
    .replace(/\\([A-Za-z]+)\.1 \|/g, (_, stream) => bars.map(n => '\\' + stream + '.' + n + ' |').join(' '))
    .replaceAll('\n', '\r\n')
}

const voices = (...rows) => '<< ' + rows.map(row => '{ ' + row + ' }').join(' \\\\ ') + ' >>'
const request = { action: 'staffRange', operation: 'exchange', streams: ['upper'], bar: '1', to: { bar: '2' } }
const exchange = (source, fields) => previewEdit(source, { ...request, ...fields })
const first = [
  voices("s4 c''4( d''4 e''4", '<g~ b>1'),
  voices("\\tuplet 3/2 { f''8[ g''8 a''8] } b''2.)^\"molto {50%} 🎵\"", "<g c'>1"),
]
const second = ["\\acciaccatura { b16 } <c'-1 e'-3>2\\p\\< d'2", "e'4-. f'4 g'2\\ff"]
const left = ['c2\\sustainOn d2', 'e2 f2\\sustainOff']
const right = ['g,1\\startTrillSpan', 'a,2 b,2\\stopTrillSpan']
const source = score({ upper: [...first, ...second], lower: [...left, ...right] })
const exchanged = score({ upper: [...second, ...first], lower: [...right, ...left] })
const pair = { ...request, streams: ['upper', 'lower'], endBar: '2', to: { bar: '3' } }

test('exchange two complete piano phrases including parallel voices and spanning lines, then reverse byte-for-byte', async () => {
  const result = await exchange(source, pair)
  assert.equal(result.source, exchanged)
  assert.deepEqual(result.focus, { stream: 'upper', bar: '3', index: 1, head: 0 })
  assert.deepEqual(result.summary, { destinationEnd: '4' })
  const events = await listEvents(result.source)
  const at = (stream, bar, index = 0) => events.find(e => e.stream === stream && e.bar === bar && e.index === index)
  assert.equal(at('upper', '3', 4).headMarks[0].tied, true)
  assert.equal(at('upper', '3', 4).voice, 2)
  assert.deepEqual(at('upper', '1').hairpinEnd, { bar: '2', index: 2 })
  assert.deepEqual(at('lower', '1').trillSpanEnd, { bar: '2', index: 1 })
  assert.deepEqual(at('lower', '3').pedalEnd, { bar: '4', index: 1 })
  assert.equal((await exchange(result.source, pair)).source, source)
})

test('the same printed bar can swap hands and reorder disjoint instruments while retaining each sound', async () => {
  const piano = score({ upper: ["c''1"], lower: ['c1'] })
  const hands = await exchange(piano, { to: { bar: '1', streams: ['lower'] } })
  assert.equal(hands.source, score({ upper: ['c1'], lower: ["c''1"] }))
  const parts = { violinOne: ["c''1"], violinTwo: ["g'1"], violaPart: [voices('a1', "e'1")], celloPart: ['d1'] }
  const change = { streams: ['violinOne', 'violinTwo'], to: { bar: '1', streams: ['celloPart', 'violaPart'] } }
  const result = await exchange(score(parts, 'quartet'), change)
  assert.equal(result.source, score({ violinOne: parts.celloPart, violinTwo: parts.violaPart,
    violaPart: parts.violinTwo, celloPart: parts.violinOne }, 'quartet'))
  assert.deepEqual(result.focus, { stream: 'celloPart', bar: '1', index: 0, head: 0 })
  const { midi, bar_map } = await playback(result.source)
  const notes = parseMidi(midi, bar_map).notes.map(n => [n.key, n.program]).sort((a, b) => a[0] - b[0])
  assert.deepEqual(notes, [[50, 40], [57, 40], [64, 40], [67, 41], [72, 42]])
})

test('exchange between different hands and measures leaves both neighbours and written repeats intact', async () => {
  const across = { endBar: '2', to: { bar: '3', streams: ['lower'] } }
  const result = await exchange(source, across)
  assert.equal(result.source, score({ upper: [...right, ...second], lower: [...left, ...first] }))
  assert.deepEqual(result.focus, { stream: 'lower', bar: '3', index: 1, head: 0 })
  assert.deepEqual(result.summary, { destinationEnd: '4' })
  assert.equal((await exchange(result.source, across)).source, source)

  const plain = score({ upper: ['r1', 'r1', 'r1', 'r1'], lower: [...left, 'c1', 'd1'] })
  const repeat = { action: 'repeat', stream: 'upper', bar: '3', index: 0, count: 2 }
  const whole = await editScore(plain, { ...repeat, end: '4' })
  const within = await exchange(whole.source, { ...across, streams: ['lower'] })
  assert.equal(within.source.slice(within.source.indexOf('upper = {')), whole.source.slice(whole.source.indexOf('upper = {')))
  assert.deepEqual((await playback(within.source)).bar_map.bars.map(b => b.n), [1, 2, 3, 4, 3, 4])
  const cut = await editScore(plain, { ...repeat, end: '3' })
  await assert.rejects(exchange(cut.source, { ...across, streams: ['lower'] }), /repeat boundary/)
})

test('match actual measure lengths across meters and keep assembly changes and nearby comments in place', async () => {
  const original = score({ upper: ["c'2.", "d'4 e'2", "f'1"], lower: ['R2.', 'R2.', 'R1'] })
    .replaceAll('\\time 4/4', '\\time 3/4')
    .replaceAll(/\\(upper|lower)\.2 \|/g, '\\time 6/8 \\$1.2 |')
    .replaceAll(/\\(upper|lower)\.3 \|/g, '\\time 4/4 \\$1.3 |')
    .replace('\\upper.2 |', '\\clef bass \\tempo 4 = 72 \\upper.2 |')
    .replace('upper.2 =', '% 🎹 Keep here\r\nupper.2 =')
  const result = await exchange(original, { bar: '2', to: { bar: '1' } })
  assert.equal(result.source, original.replace("\tc'2.\t", "\td'4 e'2\t").replace("  d'4 e'2  ", "  c'2.  "))
  await assert.rejects(exchange(original, { to: { bar: '3' } }), /same length/)
})

test('reject either side of a cut line, including an unseen line across the entire other block', async () => {
  for (const [a, b] of [['c1~', 'c1'], ['<c~ e>1', '<c d>1'], ['c1\\glissando', 'd1'],
    ['c1(', 'd1)'], ['c1\\(', 'd1\\)'], ['c1\\<', 'd1\\f'], ['c1\\sustainOn', 'd1\\sustainOff'],
    ['c1\\startTrillSpan', 'd1\\stopTrillSpan']]) {
    const text = score({ upper: [voices('r1', a), voices('r1', b)], lower: ['e1', 'g1'] })
    for (const bar of ['1', '2']) {
      await assert.rejects(editScore(text, { ...request, bar, to: { bar, streams: ['lower'] } }), /selection boundary/)
      await assert.rejects(editScore(text, { ...request, bar, streams: ['lower'], to: { bar, streams: ['upper'] } }), /selection boundary/)
    }
  }
  const enclosing = score({ upper: ["c'1"], lower: ['c1(', 'd1', 'e1)'] })
  await assert.rejects(exchange(enclosing, { to: { bar: '2', streams: ['lower'] } }), /selection boundary/)
})

test('protect lyrics, inline commands and internal comments on both sides, even on the last staff', async () => {
  const text = score({ violinOne: ["c'4 d'4 e'4 f'4"], violinTwo: ["g'1"] }, 'quartet')
    .replace('\\new StaffGroup <<', '<<')
  const singing = await editScore(text, { action: 'lyrics', stream: 'violinOne', bar: '1', index: 0, verse: 1, text: 'Gu-ten Mor-gen' })
  for (const [from, to] of [['violinOne', 'violinTwo'], ['violinTwo', 'violinOne']])
    await assert.rejects(exchange(singing.source, { streams: [from], to: { bar: '1', streams: [to] } }), /lyrics/)
  for (const music of ['c2 % preserve\n d2', 'c2 \\clef treble d2', 'c2 \\tempo 4=89 d2']) {
    for (const at of [0, 3]) {
      const lower = ['c1', 'd1', 'e1', 'f1']
      lower[at] = music
      await assert.rejects(exchange(score({ upper: ["a'1", "b'1"], lower }), pair), /comments and changes/)
    }
  }
})

test('no overlap, mismatched staves, implicit extension, replacement option or cross-mode exchange', async () => {
  for (const replace of [false, true])
    await assert.rejects(exchange(source, { ...pair, replace }), { code: 'invalid_edit', message: 'An exchange cannot replace music.' })
  await assert.rejects(exchange(source, { endBar: '2' }), /overlap/)
  await assert.rejects(exchange(source, { ...pair, to: { bar: '1', streams: ['lower', 'upper'] } }), /overlap/)
  await assert.rejects(exchange(source, { ...pair, to: { bar: '4' } }), /Add bars/)
  for (const streams of [['upper'], ['upper', 'upper'], ['upper', 'missing']])
    await assert.rejects(exchange(source, { ...pair, to: { bar: '3', streams } }), { code: 'invalid_edit' })
  const drums = score({ drumPart: ['bd4 sn4 hh4 hh4', 'sn2 bd2'] }, 'jazz')
  const result = await exchange(drums, { streams: ['drumPart'] })
  assert.equal(result.source, score({ drumPart: ['sn2 bd2', 'bd4 sn4 hh4 hh4'] }, 'jazz'))
  await assert.rejects(exchange(drums, { streams: ['upper', 'lower'], to: { bar: '2', streams: ['bassPart', 'drumPart'] } }), /percussion/)
})

test('a preview never writes and one guarded revision exchanges both sides atomically', async t => {
  const dir = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-exchange-')))
  t.after(() => fs.rm(dir, { recursive: true, force: true }))
  const doc = await createProject(path.join(dir, 'Exchange'), source)
  const rendered = await previewEdit(doc.source, pair, { pages: true })
  assert.ok(rendered.pages[0].anchors.some(a => a.a === 'n:upper.3:1/h0'))
  assert.ok(rendered.pages[0].anchors.some(a => a.a === 'n:upper.3:1/m0' && a.role === 'slur'))
  assert.ok(rendered.pages[0].anchors.some(a => a.a === 'n:upper.3:4/t0' && a.role === 'tie'))
  assert.deepEqual(rendered.summary, { destinationEnd: '4' })
  assert.equal((await readScore(doc.directory)).source, source)
  assert.deepEqual(await listHistory(doc.directory), [])
  const saved = await applyEdit(doc.directory, doc.hash, pair)
  assert.deepEqual(saved.focus, rendered.focus)
  assert.equal((await readScore(doc.directory)).source, exchanged)
  const history = await listHistory(doc.directory)
  assert.equal(history.length, 2)
  assert.equal(await readSnapshot(doc.directory, history[0].id), exchanged)
  assert.equal(await readSnapshot(doc.directory, history[1].id), source)
  await assert.rejects(applyEdit(doc.directory, doc.hash, pair), /score changed/)
  assert.deepEqual(await listHistory(doc.directory), history)
})
