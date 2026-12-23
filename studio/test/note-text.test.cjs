'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { engrave, playback } = require('../engine.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { textSlot, editText } = require('../note-text.cjs')

const score = music => emptyScore('empty', 'Etüde')
  .replace('melody.1 =', '% 🎼 ^"dolce" _"rit."\nmelody.1 =')
  .replace('R1', music).replaceAll('\n', '\r\n')
const point = { stream: 'melody', bar: '1', index: 0, head: 0 }
const slot = (value, direction = 'up') => ({ kind: 'text', value, direction })

async function apply(source, change) {
  const result = await editScore(source, { ...point, action: 'text', ...change })
  assert.deepEqual(result.focus, { ...point, head: change.head ?? 0 })
  return result.source
}

async function textAnchors(source) {
  const { anchors } = (await engrave(source)).pages[0]
  return new Map(anchors.filter(a => a.role === 'text').map(a => [a.a, a]))
}

test('native text slots include head digits and distinguish printed markup from plain text', async () => {
  const source = score("<c'-1 g'>4-.\\p^\"dolce\"_\"rit.\"-\"meno\"^\\markup { feroce } d'4 r2")
  const [chord] = await listEvents(source)
  assert.deepEqual(chord.postMarks.slice(3), [slot('dolce'), slot('rit.', 'down'), slot('meno'), null])
  const anchors = await textAnchors(source)
  assert.equal(anchors.size, 4)
  for (const [i, token] of ['^"dolce"', '_"rit."', '-"meno"', '^\\markup'].entries()) {
    const anchor = anchors.get('n:melody.1:0/m' + (i + 3))
    assert.ok(anchor?.width > 0 && anchor.height > 0)
    assert.ok(source.split('\n')[anchor.line - 1].startsWith(token, anchor.col))
  }
  assert.ok(anchors.get('n:melody.1:0/m3').top < anchors.get('n:melody.1:0/m4').top)
  for (const markIndex of [0, 1, 2, 6, 7, -1, 3.5, '3', null])
    await assert.rejects(apply(source, { markIndex, value: 'cantabile' }), { code: 'invalid_edit' })
})

test('quotes, Unicode and code-like characters round-trip as one literal instruction', async () => {
  const music = "<c'-1 g'>4-.\\p d'4 r2"
  const source = score(music)
  const value = 'Très "doux" – \\n \\markup { "a" } 50% \\'
  const written = await apply(source, { value, direction: 'down', head: 1 })
  assert.equal(written, score(music.replace('>4', '>4_' + JSON.stringify(value))))
  const [chord] = await listEvents(written)
  assert.deepEqual(chord.postMarks, [
    { kind: 'fingering', value: '1', head: 0 }, slot(value, 'down'),
    { kind: 'articulation', value: '-.' }, { kind: 'dynamic', value: 'p' },
  ])
  assert.deepEqual((await playback(written)).midi, (await playback(source)).midi)
  assert.ok((await textAnchors(written)).has('n:melody.1:0/m1'))
  const changed = await apply(written, { value: 'leise "weiter"', markIndex: 1 })
  assert.equal(changed, score(music.replace('>4', '>4_"leise \\"weiter\\""')))
  assert.equal(await apply(changed, { value: '', markIndex: 1 }), source)
})

test('repeated instructions retain unrelated source, neutral direction and exact spacing', async () => {
  const music = "c'1^  \"dolce\"  - \t\"dolce\"_\"rit.\""
  const source = score(music)
  const inserted = await apply(source, { value: 'dolce' })
  assert.equal(inserted, score("c'1^\"dolce\"" + music.slice(3)))
  assert.equal(await apply(inserted, { value: '', markIndex: 0 }), source)
  assert.equal(await apply(source, { value: 'dolce', direction: 'up', markIndex: 1 }), source)
  const changed = await apply(source, { value: 'poco', markIndex: 1 })
  assert.equal(changed, score(music.replace('- \t"dolce"', '- \t"poco"')))
  const below = await apply(changed, { value: 'poco', direction: 'down', markIndex: 1 })
  assert.equal(below, changed.replace('- \t"poco"', '_ \t"poco"'))
  const removed = await apply(below, { value: '', markIndex: 2 })
  assert.equal(removed, score("c'1^  \"dolce\"  _ \t\"poco\""))
  assert.equal((await textAnchors(removed)).size, 2)

  const original = score("c'1^  \"très \\dolce\"")
  const flipped = await apply(original, { markIndex: 0, value: 'très \\dolce', direction: 'down' })
  assert.equal(flipped, score("c'1_  \"très \\dolce\""))
})

test('rest, beam and tie annotations stay on their original event', async () => {
  for (const music of ['R1', "r4 c'2.", "c'8[ d'8] r2.", "c'4~\\p c'4 r2"]) {
    const source = score(music)
    const written = await apply(source, { value: 'rit.' })
    const [event] = await listEvents(written)
    assert.deepEqual(event.postMarks[0], slot('rit.'))
    assert.ok((await textAnchors(written)).has('n:melody.1:0/m0'))
    assert.equal(await apply(written, { markIndex: 0, value: '' }), source)
  }
  const compact = score("c'4\\p^\"dolce\"d'4 r2")
  const removed = await apply(compact, { markIndex: 1, value: '' })
  assert.equal(removed, score("c'4\\p d'4 r2"))
  assert.equal((await textAnchors(removed)).size, 0)
})

test('move only the addressed instruction among other texts and onto a rest', async () => {
  const music = "<c'-1 g'>4^\"dolce\"_  \"rit. \\\"poco\\\"\" d'4^\"lento\" r2"
  const instruction = '_  "rit. \\"poco\\""'
  const source = score(music)
  async function move(s, index, markIndex, target) {
    const to = { ...point, index: target }
    const result = await editScore(s, { ...point, action: 'text', index, markIndex, to })
    assert.deepEqual(result.focus, to)
    return result.source
  }
  const moved = await move(source, 0, 2, 1)
  assert.equal(moved, score(music.replace(instruction, '').replace("d'4", "d'4" + instruction)))
  const [chord, note] = await listEvents(moved)
  assert.deepEqual(chord.postMarks[1], slot('dolce'))
  assert.deepEqual(note.postMarks, [slot('rit. "poco"', 'down'), slot('lento')])
  const anchors = await textAnchors(moved)
  assert.ok(anchors.has('n:melody.1:1/m0') && anchors.has('n:melody.1:1/m1'))
  const rest = await move(moved, 1, 0, 2)
  assert.equal(rest, score(music.replace(instruction, '').replace('r2', 'r2' + instruction)))
  assert.ok((await textAnchors(rest)).has('n:melody.1:2/m0'))
  assert.equal(await move(rest, 2, 0, 1), moved)
  await assert.rejects(move(score(music.replace('lento', 'dolce')), 0, 1, 1), { code: 'unsupported_edit' })
  await assert.rejects(move(source, 0, 0, 1), { code: 'invalid_edit' })
})

test('new command boundaries separate underscores and portato without reformatting existing prefixes', async () => {
  const above = score("c'4\\fermata^\"dolce\" d'4 r2")
  const below = await apply(above, { markIndex: 1, value: 'dolce', direction: 'down' })
  assert.equal(below, score("c'4\\fermata _\"dolce\" d'4 r2"))
  assert.ok((await textAnchors(below)).has('n:melody.1:0/m1'))
  for (const sign of ['_2', '-_', '_"rit."']) {
    const source = score("c'4\\fermata^\"dolce\"" + sign + " d'4 r2")
    const result = await apply(source, { markIndex: 1, value: '' })
    assert.equal(result, score("c'4\\fermata " + sign + " d'4 r2"))
    await engrave(result)
  }
  const compact = score("c'1\\p_\"dolce\"")
  assert.equal(await apply(compact, { markIndex: 1, value: 'rit.' }), score("c'1\\p_\"rit.\""))
})

test('unsafe text remains inaccessible without changing the slots of later signs', async () => {
  const source = score("c'1^\"line\\nsecond\"_\"rit.\"")
  assert.deepEqual((await listEvents(source))[0].postMarks, [null, slot('rit.', 'down')])
  await assert.rejects(apply(source, { value: '', markIndex: 0 }), { code: 'invalid_edit' })
  assert.equal(await apply(source, { value: 'fine', markIndex: 1 }), score("c'1^\"line\\nsecond\"_\"fine\""))
  assert.equal(textSlot({ kind: 'markup', text: 'dolce' }), null)
  assert.equal(textSlot({ kind: 'text', text: 'dolce', dir: 'sideways' }), null)
  const max = '𝄞'.repeat(160)
  assert.deepEqual(textSlot({ kind: 'text', text: max }), slot(max))
  const written = await apply(score("c'1"), { value: max })
  assert.deepEqual((await listEvents(written))[0].postMarks[0], slot(max))
  for (const value of [undefined, null, 2, {}, '', '  ', '\t', 'a\nb', 'a\rb', '\0', '\u0085',
    'a\u2028b', 'a\u2029b', '\u202ex', '\u200b', '\ud800', max + 'x']) {
    assert.equal(textSlot({ kind: 'text', text: value }), null)
    assert.throws(() => editText({ change: { action: 'text', value } }), { code: 'invalid_edit' })
  }
  await assert.rejects(apply(source, { direction: 'sideways', value: 'dolce' }), { code: 'invalid_edit' })
})

test('a stale or incomplete text locator cannot overwrite an unrelated token', () => {
  const mark = { kind: 'text', text: 'dolce', dir: 'up' }
  const event = { end: 2, post: [mark], slots: [mark] }
  const change = { action: 'text', markIndex: 0, value: '' }
  for (const token of ['^"other"', '_"dolce"', '^"dolce', '^\\markup { dolce }', '^"dolce"\\p']) {
    const marks = () => ({ start: 2, end: 2 + token.length, token })
    assert.throws(() => editText({ source: 'c1' + token, event, change, marks, focus: point }),
      { code: 'unsupported_edit' })
  }
})
