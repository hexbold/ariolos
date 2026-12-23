'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { editEnsemble, readEnsemble, projectPart } = require('../ensemble.cjs')
const { check, inspect, engrave } = require('../engine.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { makeIndex } = require('../renderer/notation.js')

const soprano = 'sopranoPart', alto = 'altoPart'
const treble = [soprano, 1, 'Gu ten Mor gen']
const second = [soprano, 2, 'Glück für dich heut']
const low = [alto, 1, 'Tie fe Tö ne']
const parts = [[soprano], [alto], ['upper', 'lower']]
let song

async function lyrics(source, stream, change) {
  const result = await editScore(source, { action: 'lyrics', stream, bar: '1', index: 0, verse: 1, ...change })
  assert.equal(result.focus.stream, stream)
  return result.source
}

test.before(async () => {
  const piano = emptyScore('piano', '🎵 Sänger')
    .replace('upper.1 = { R1 }', "upper.1 = { c'4 d'4 e'4 f'4 }")
    .replace('lower.1 = { R1 }', 'lower.1 = { c2 g2 }').replaceAll('\n', '\r\n')
  const group = await editEnsemble(piano, { action: 'ensemble',
    parts: [{ instrument: 'soprano' }, { instrument: 'alto', join: true }, { id: 'upper' }] })
  const music = group.source.replace('sopranoPart.1 = { R1 }', "sopranoPart.1 = { g'4 a'4 b'4 c''4 }")
    .replace('altoPart.1 = { R1 }', "altoPart.1 = { c'4 d'4 e'4 f'4 }")
  // The declaration order is deliberately different from the printed one.
  const bottom = await lyrics(music, alto, { text: 'Tie-fe Tö-ne' })
  const duet = await lyrics(bottom, soprano, { text: 'Gu-ten Mor-gen' })
  song = await lyrics(duet, soprano, { verse: 2, text: second[2] })
  assert.ok(song.indexOf('Tie -- fe') < song.indexOf('Gu -- ten'))
})

async function printed(source, instruments, verses) {
  const verdict = await check(source)
  assert.deepEqual(verdict.errors, [])
  assert.equal(verdict.warnings.some(w => w.code === 'lyrics.count'), false)
  // The engraver accepts unused declarations. Such a part can still look
  // right while every syllable becomes inaccessible to the editor.
  assert.equal((source.match(/\\lyricmode\b/g) || []).length, verses.length)
  assert.equal((source.match(/\\lyricsto\b/g) || []).length, verses.length)
  const summary = await inspect(source)
  assert.deepEqual(summary.parts.map(p => p.streams), instruments)
  assert.deepEqual((await readEnsemble(source)).map(p => p.streams), instruments)
  const layout = await engrave(source)
  const events = await listEvents(source)
  const index = makeIndex({ ...layout, summary }, events)
  const marks = index.marks.flat().filter(m => m.role === 'lyric' && /^l:\d+:\d+$/.test(m.anchor.a))
  const expected = verses.flatMap(([stream, verse, words], order) => words.split(' ').map((word, i) =>
    ['l:' + order + ':' + i, stream, i, verse, word]))
  assert.deepEqual(marks.map(m => [m.anchor.a, m.event.stream, m.event.index, m.verse, m.value]).sort(), expected.sort())
  assert.ok(marks.every(m => m.editable))
  assert.deepEqual(layout.pages.flatMap(p => p.anchors.filter(a => /^l:\d+:\d+$/.test(a.a)).map(a => a.a)).sort(),
    expected.map(([anchor]) => anchor).sort())
  return marks
}

async function part(source, streams, verses) {
  const projection = await projectPart(source, streams[0])
  assert.deepEqual(projection.part.streams, streams)
  const marks = await printed(projection.source, [streams], verses)
  return { source: projection.source, marks }
}

test('project both singers and the accompaniment separately, with only their own verses and editable anchors', async () => {
  await printed(song, parts, [treble, second, low])
  const high = await part(song, [soprano], [treble, second])
  assert.doesNotMatch(high.source, /Tie -- fe/)
  const bottom = await part(song, [alto], [low])
  assert.doesNotMatch(bottom.source, /Gu -- ten|Glück/)
  await part(song, ['upper', 'lower'], [])

  // The alto's context 2 becomes 0 when projected. Use the singer and
  // verse address from the part to change the same word in the score.
  const mark = bottom.marks.find(m => m.value === 'Tö')
  assert.equal(mark.anchor.a, 'l:0:2')
  const edit = { verse: mark.verse, index: mark.event.index, value: 'Büh' }
  const local = await lyrics(bottom.source, mark.event.stream, edit)
  const full = await lyrics(song, mark.event.stream, edit)
  assert.equal(full, song.replace('Tö -- ne', 'Büh -- ne'))
  assert.equal((await projectPart(full, alto)).source, local)
  assert.equal((await projectPart(full, soprano)).source, high.source)
})

test('reorder the grouped singers below the piano, then edit only the second verse of the lower singer', async () => {
  const change = { action: 'ensemble', stream: soprano, bar: '1', index: 2, selected: 2,
    parts: [{ id: 'upper' }, { id: alto, join: false }, { id: soprano, name: 'Sopran', join: true }] }
  const result = await editEnsemble(song, change)
  const order = [parts[2], parts[1], parts[0]]
  assert.deepEqual(result.focus, { stream: soprano, bar: '1', index: 2, head: 0 })
  assert.deepEqual((await readEnsemble(result.source)).map(p => p.join), [false, false, true])
  assert.ok(!result.source.replaceAll('\r\n', '').includes('\n'))
  await printed(result.source, order, [low, treble, second])
  const high = await part(result.source, [soprano], [treble, second])
  const mark = high.marks.find(m => m.value === 'Glück')
  const changed = await lyrics(result.source, mark.event.stream, { verse: mark.verse, value: 'Zeit' })
  assert.equal(changed, result.source.replace('Glück für', 'Zeit für'))
  await printed(changed, order, [low, treble, [soprano, 2, 'Zeit für dich heut']])
  await part(changed, [alto], [low])
  await part(changed, ['upper', 'lower'], [])
})

test('a lyric in the lower hand stays inside the piano brace, separate from both singers', async () => {
  const withPiano = await lyrics(song, 'lower', { text: 'Tief hier' })
  const bass = ['lower', 1, 'Tief hier']
  await printed(withPiano, parts, [treble, second, low, bass])
  const piano = await part(withPiano, ['upper', 'lower'], [bass])
  assert.equal(piano.marks[0].event.stream, 'lower')
  assert.doesNotMatch(piano.source, /Tie -- fe|Gu -- ten|Glück/)
  await part(withPiano, [alto], [low])
})

test('after removing the last verse, named Voices still allow part views, ensemble changes and new lyrics', async () => {
  const remove = { remove: true }
  const noAlto = await lyrics(song, alto, remove)
  await part(noAlto, [alto], [])
  await part(noAlto, [soprano], [treble, second])
  const one = await lyrics(noAlto, soprano, { verse: 2, ...remove })
  const plain = await lyrics(one, soprano, remove)
  assert.equal((plain.match(/\\new Voice\b/g) || []).length, 2)
  await printed(plain, parts, [])
  await part(plain, [soprano], [])
  const renamed = await editEnsemble(plain, { action: 'ensemble',
    parts: [{ id: soprano }, { id: alto, join: true, name: 'Alt' }, { id: 'upper' }] })
  const restored = await lyrics(renamed.source, alto, { text: 'Tie-fe Tö-ne' })
  assert.equal((restored.match(/\\new Voice\b/g) || []).length, 2)
  await printed(restored, parts, [low])
  await part(restored, [alto], [low])
  await assert.rejects(editEnsemble(restored, { action: 'ensemble',
    parts: [{ id: soprano }, { id: 'upper' }], remove: [alto] }), { code: 'unsupported_edit' })
})
