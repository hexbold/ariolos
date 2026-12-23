'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { editBarBlock } = require('../append-bar.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, playback } = require('../engine.cjs')

const blocked = { code: 'unsupported_edit' }
const invalid = { code: 'invalid_edit' }
const change = (source, operation, bar, extra = {}) =>
  editBarBlock(source, { action: 'bars', operation, bar, ...extra })
const remove = (source, bar, endBar) => change(source, 'remove', bar, { endBar })
const duplicate = (source, bar, endBar) => change(source, 'duplicate', bar, { endBar })
const melody = (...music) => emptyScore('empty', 'Takte 🎵')
  .replace('melody.1 = { R1 }', music.map((m, i) => 'melody.' + (i + 1) + ' = { ' + m + ' }').join('\n'))
  .replace('\\melody.1 |', music.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))

async function verify(source, order) {
  const { parseMidi } = await import('../renderer/player-midi.js')
  const [{ errors, warnings }, { pages }, { midi, bar_map }] = await Promise.all([
    check(source), engrave(source), playback(source),
  ])
  assert.deepEqual(errors, [])
  assert.ok(!warnings.some(w => w.code === 'lyrics.count'))
  assert.deepEqual(pages.flatMap(p => p.measures.map(m => m.n)), [...new Set(order)])
  assert.deepEqual(bar_map.bars.map(b => b.n), order)
  return { notes: parseMidi(midi, bar_map).notes, anchors: pages.flatMap(p => p.anchors) }
}

test('one complete piano passage is duplicated in order across both staves, with internal ties and comments', async () => {
  const original = emptyScore('piano', 'Zwei Hände 🎶')
    .replace('upper.1 = { R1 }\nlower.1 = { R1 }', [
      "upper.1 = { c'1 }", 'lower.1 = { c1 }',
      '% 🎵 \\upper.3 |', "upper.2  = { <d'~ f'-2>1^\"über 100%\" }", 'lower.2 = { d1( }',
      "upper.3 = { <d' g'>1 }", 'lower.3 = { e1) } % lower.4 = { R1 }',
      "upper.4 = { a'1 }", 'lower.4 = { f1 }',
    ].join('\n'))
    .replaceAll(/\\(upper|lower)\.1 \|/g, '\\$1.1 | \\$1.2 | \\$1.3 | % \\$1.9 |\n  \\$1.4 |')
    .replaceAll('\n', '\r\n')
  const result = await change(original, 'duplicate', '2', { endBar: '3', stream: 'lower' })
  const { source } = result
  assert.deepEqual(result.focus, { stream: 'lower', bar: '4', index: 0, head: 0 })
  assert.deepEqual(result.summary, {
    operation: 'duplicate', start: 3, first: '4', before: 4, after: 6, count: 2, staves: 2,
  })
  assert.ok(source.includes("upper.4  = { <d'~ f'-2>1^\"über 100%\" }\r\nlower.4 = { d1( }"))
  assert.equal(source.match(/% 🎵/g).length, 1)
  assert.equal(source.match(/% lower\.4/g).length, 1)
  assert.doesNotMatch(source, /(?<!\r)\n/)
  const { notes, anchors } = await verify(source, [1, 2, 3, 4, 5, 6])
  assert.deepEqual(notes.filter(n => n.key >= 60).map(n => n.key), [60, 62, 65, 67, 62, 65, 67, 69])
  assert.deepEqual(notes.filter(n => n.key < 60).map(n => n.key), [48, 50, 52, 50, 52, 53])
  assert.equal(anchors.filter(a => a.role === 'tie').length, 2)
  assert.equal(anchors.filter(a => a.role === 'slur').length, 2)
  assert.equal((await remove(source, '4', '5')).source, original)
  await assert.rejects(duplicate(original, '1', '2'), blocked)
  await assert.rejects(remove(original, '3', '4'), blocked)
})

test('insert, prepend and append preserve drum mode, meter, two-digit labels and the final stroke', async () => {
  const original = emptyScore('jazz', 'Ensemble')
    .replaceAll('4/4', '5/4').replaceAll('{ R1 }', '{ R1*5/4 }')
    .replace('drumPart.1 = \\drummode { R1*5/4 }', 'drumPart.1 = \\drummode { bd4 sn4 bd4 sn4 bd4 }')
  for (const [operation, start] of [['insertBefore', 0], ['insert', 1], ['append', 1]]) {
    const { source, focus, summary } = await change(original, operation, operation === 'append' ? undefined : '1',
      { count: 10, stream: 'lower' })
    assert.deepEqual(summary, { operation, start, first: String(start + 1), before: 1, after: 11, count: 10, staves: 6 })
    assert.equal(focus.bar, summary.first)
    assert.equal(source.match(/drumPart\.\d+ = \\drummode \{ R1\*5\/4 \}/g).length, 10)
    assert.equal(source.match(/\.11 \| \\bar "\|\."/g).length, 6)
    assert.ok(source.includes('drumPart.' + (start ? 1 : 11) + ' = \\drummode { bd4 sn4 bd4 sn4 bd4 }'))
    const { notes } = await verify(source, Array.from({ length: 11 }, (_, i) => i + 1))
    assert.equal(notes.length, 5)
    assert.equal((await remove(source, focus.bar, String(start + 10))).source, original)
  }
})

test('prepend before the opening rehearsal mark or repeat, after the initial settings', async () => {
  const first = melody("c'1", "d'1").replace('melody.1 =', '% 🎵 erste Note\n  melody.1 =')
  for (const prefix of ['\\sectionLabel "Anfang" ', '\\mark \\default ', '\\repeat volta 2 { ']) {
    const repeat = prefix.includes('volta')
    const original = first.replace('\\melody.1 |', prefix + '\\melody.1 |' + (repeat ? ' }' : ''))
      .replaceAll('\n', '\r\n')
    const { source, focus } = await change(original, 'insertBefore', '1', { count: 2 })
    assert.equal(focus.bar, '1')
    assert.ok(source.includes('\\tempo 4 = 96\r\n  \\melody.1 | \\melody.2 | ' + prefix + '\\melody.3 |'))
    assert.ok(source.includes("% 🎵 erste Note\r\n  melody.3 = { c'1 }"))
    const { notes } = await verify(source, repeat ? [1, 2, 3, 3, 4] : [1, 2, 3, 4])
    assert.deepEqual(notes.map(n => n.key), repeat ? [60, 60, 62] : [60, 62])
    assert.equal((await remove(source, '1', '2')).source, original)
  }
})

test('the pickup keeps its number and at least one full measure must remain', async () => {
  const original = melody("c'1", "d'1", "e'1")
    .replace('melody.1 =', "melody.0 = { g'4 }\nmelody.1 =")
    .replace('\\melody.1 |', '\\partial 4 \\melody.0 | \\melody.1 |')
  const { source, summary } = await change(original, 'insertBefore', '1', { count: 2 })
  assert.equal(summary.start, 1)
  assert.equal(summary.first, '1')
  assert.equal(summary.before, 4)
  assert.equal((await change(original, 'insert', '0', { count: 2 })).source, source)
  await verify(source, [0, 1, 2, 3, 4, 5])
  assert.equal((await remove(source, '1', '2')).source, original)
  const end = await remove(original, '2', '3')
  assert.deepEqual(end.summary, { operation: 'remove', start: 2, first: '2', before: 4, after: 2, count: 2, staves: 1 })
  assert.equal(end.focus.bar, '1')
  await verify(end.source, [0, 1])
  await assert.rejects(remove(original, '1', '3'), /Keep at least one full measure/)
  for (const operation of ['insertBefore', 'duplicate', 'remove'])
    await assert.rejects(change(original, operation, '0'), blocked)
})

test('changes and double strokes stay anchored, interior changes and missing endpoints block a whole edit', async () => {
  const base = melody("c'1", "d'1", "f'1", "g'1")
  for (const marker of ['\\tempo 4 = 112', '\\time 2/2', '\\key ef \\major', '\\clef bass', '\\mark \\default',
    '\\sectionLabel "B"', '\\bar "||"']) {
    const original = base.replace('\\melody.3 |', marker + ' \\melody.3 |')
    await assert.rejects(remove(original, '2', '3'), blocked)
    await assert.rejects(duplicate(original, '2', '3'), blocked)
    const { source } = await change(original, 'insertBefore', '3', { count: 2 })
    if (marker.includes('bar')) assert.ok(source.includes('\\melody.2 | ' + marker + ' \\melody.3 |'))
    else assert.ok(source.includes('\\melody.4 | ' + marker + ' \\melody.5 |'))
    assert.equal((await remove(source, '3', '4')).source, original)
  }
  const inline = base.replace("f'1", "f'2 \\clef bass g2")
  await assert.rejects(remove(inline, '2', '3'), blocked)
  await assert.rejects(duplicate(inline, '2', '3'), blocked)
  const mixed = base.replace("f'1", "f'2.").replace("g'1", "g'2.")
    .replace('\\melody.3 |', '\\time 3/4 \\melody.3 |')
  for (const [operation, rest] of [['insertBefore', 'R1'], ['insert', 'R2.']]) {
    const { source, focus } = await change(mixed, operation, '3', { count: 2 })
    assert.ok(source.includes('melody.' + focus.bar + ' = { ' + rest + ' }'))
    await verify(source, [1, 2, 3, 4, 5, 6])
  }
})

test('all boundaries, including a split in the middle of a long line, must be closed', async () => {
  for (const [start, stop] of [['(', ')'], ['\\(', '\\)'], ['\\<', '\\f'],
    ['\\sustainOn', '\\sustainOff'], ['\\startTrillSpan', '\\stopTrillSpan']]) {
    const original = melody("c'1" + start, "d'1", "e'1", "f'1" + stop, "g'1")
    await assert.rejects(duplicate(original, '2', '3'), blocked)
    await assert.rejects(remove(original, '2', '3'), blocked)
    await assert.rejects(change(original, 'insertBefore', '3', { count: 4 }), blocked)
    const { source } = await duplicate(original, '1', '4')
    assert.equal((await remove(source, '5', '8')).source, original)
  }
  for (const start of ['~', '\\glissando']) {
    const original = melody("c'1", "d'1" + start, "d'1", "g'1")
    await assert.rejects(change(original, 'insert', '2', { count: 3 }), blocked)
    await assert.rejects(duplicate(original, '1', '2'), blocked)
    await assert.rejects(remove(original, '3', '4'), blocked)
  }
})

test('a tie in the second voice remains a single played note across the whole copied block', async () => {
  const original = melody("<< { \\tuplet 3/2 { c'8 d'8 e'8 } g'2. } \\\\ { a1~ } >>",
    "<< { \\grace { c'8 } g'1 } \\\\ { a1 } >>", "f'1")
  await assert.rejects(change(original, 'insert', '1', { count: 2 }), blocked)
  await assert.rejects(remove(original, '2', '3'), blocked)
  const { source } = await duplicate(original, '1', '2')
  const { notes } = await verify(source, [1, 2, 3, 4, 5])
  assert.deepEqual(notes.filter(n => n.key === 57).map(n => [n.time, n.end]), [[0, 5], [5, 10]])
  assert.equal((await remove(source, '3', '4')).source, original)
})

test('insertion outside a volta preserves all passes and both endings, including a closing repeat', async () => {
  const original = melody("c'1", "d'1", "e'1", "f'1", "g'1")
    .replace('\\melody.3 | \\melody.4 | \\melody.5 |',
      '\\repeat volta 3 { \\melody.3 | } \\alternative { { \\melody.4 | } { \\melody.5 | } }')
  const added = await change(original, 'append', undefined, { count: 2 })
  assert.equal((await change(original, 'insert', '5', { count: 2 })).source, added.source)
  const { notes } = await verify(added.source, [1, 2, 3, 4, 3, 4, 3, 5, 6, 7])
  assert.deepEqual(notes.map(n => n.key), [60, 62, 64, 65, 64, 65, 64, 67])
  const before = await duplicate(added.source, '1', '2')
  await verify(before.source, [1, 2, 3, 4, 5, 6, 5, 6, 5, 7, 8, 9])
  assert.equal((await remove(before.source, '3', '4')).source, added.source)
  await assert.rejects(duplicate(added.source, '2', '7'), blocked)
  await assert.rejects(remove(added.source, '2', '6'), blocked)
  await assert.rejects(change(added.source, 'insertBefore', '4', { count: 3 }), blocked)
  await assert.rejects(change(added.source, 'insert', '3', { count: 3 }), blocked)
})

test('silent bars can move around two verses, but no sung position can be added or deleted', async () => {
  const initial = melody("c'1", 'R1', 'R1', "d'1", "e'1")
  const verse = { action: 'lyrics', stream: 'melody', bar: '1', index: 0 }
  const one = await editScore(initial, { ...verse, verse: 1, text: 'Er-ste Zeil’' })
  const { source } = await editScore(one.source, { ...verse, verse: 2, text: 'Sing _ mit' })
  for (const operation of ['duplicate', 'remove']) {
    await assert.rejects(change(source, operation, '3', { endBar: '4' }), /shift the lyrics/)
    const result = await change(source, operation, '2', { endBar: '3' })
    const n = operation === 'duplicate' ? 7 : 3
    const { anchors } = await verify(result.source, Array.from({ length: n }, (_, j) => j + 1))
    assert.deepEqual(anchors.filter(a => a.role === 'lyric').map(a => a.a).sort(),
      ['l:0:0', 'l:0:0/hyphen', 'l:0:1', 'l:0:2', 'l:1:0', 'l:1:1'])
    const events = await listEvents(result.source)
    assert.deepEqual(events.find(e => e.lyrics).lyrics.slots.map(s => s.bar), ['1', String(n - 1), String(n)])
  }
  const leading = await change(source, 'insertBefore', '1', { count: 2 })
  assert.equal((await remove(leading.source, '1', '2')).source, source)
})

test('malformed or reversed ranges, unsafe counts and stale labels cannot fall back to a different edit', async () => {
  const source = melody('R1', 'R1', 'R1')
  for (const count of [0, -1, 3.5, '2', 129, null]) await assert.rejects(change(source, 'append', undefined, { count }), invalid)
  for (const item of [{ operation: 'other' }, { operation: 'toString' }, { operation: 'duplicate', endBar: 2 },
    { operation: 'remove', endBar: '1' }, { operation: 'duplicate', endBar: '4' }, { operation: 'remove', count: 2 },
    { operation: 'insert', endBar: '3' }, { operation: 'insertBefore', stream: 'no' }, { operation: 'insert', bar: 2 }])
    await assert.rejects(editBarBlock(source, { action: 'bars', bar: '2', ...item }), invalid)
  await assert.rejects(editBarBlock(source, { action: 'bars', operation: 'append', count: 2 },
    { signal: AbortSignal.abort() }), { name: 'AbortError' })
})

test('one previewed edit writes all bars and staves together with no intermediate revisions', async t => {
  const fs = require('node:fs/promises')
  const path = require('node:path')
  const { tmpdir } = require('node:os')
  const { previewEdit, applyEdit } = require('../session.cjs')
  const { createProject, listHistory, readSnapshot, readScore } = require('../project.cjs')
  const dir = await fs.realpath(await fs.mkdtemp(path.join(tmpdir(), 'ariolos-bar-block-')))
  t.after(() => fs.rm(dir, { recursive: true, force: true }))
  const original = emptyScore('quartet', 'Block').replace('violinOne.1 = { R1 }', "violinOne.1 = { e''1 }")
  const doc = await createProject(path.join(dir, 'Quartet'), original)
  const request = { action: 'bars', operation: 'insertBefore', bar: '1', count: 4, stream: 'violaPart' }
  const draft = await previewEdit(original, request, { pages: true })
  assert.equal(draft.summary.staves, 4)
  assert.equal(draft.pages.flatMap(p => p.measures).length, 5)
  assert.deepEqual(await listHistory(doc.directory), [])
  assert.equal((await readScore(doc.directory)).hash, doc.hash)
  const saved = await applyEdit(doc.directory, doc.hash, request)
  assert.deepEqual(saved.focus, draft.focus)
  const history = await listHistory(doc.directory)
  assert.equal(history.length, 2)
  assert.equal(await readSnapshot(doc.directory, history[1].id), original)
  const final = await readSnapshot(doc.directory, history[0].id)
  assert.equal((await readScore(doc.directory)).source, final)
  assert.equal((await remove(final, '1', '4')).source, original)
  await assert.rejects(applyEdit(doc.directory, doc.hash, request), /score changed/)
  await assert.rejects(applyEdit(doc.directory, saved.hash,
    { action: 'bars', operation: 'remove', bar: '1', endBar: '5' }), /Keep at least one full measure/)
  assert.deepEqual(await listHistory(doc.directory), history)
})
