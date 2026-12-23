'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, playback } = require('../engine.cjs')
const { editScore, listEvents } = require('../edit.cjs')

const score = (...bars) => emptyScore('empty', 'Étude')
  .replace('melody.1 = { R1 }', '% 🎼 \\glissando \\caesura \\breathe\n' +
    bars.map((music, i) => 'melody.' + (i + 1) + ' = { ' + music + ' }').join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' ')).replaceAll('\n', '\r\n')
const point = { stream: 'melody', bar: '1', index: 0, head: 0 }

async function apply(source, action, value, options = {}) {
  const { stream, bar, index, head } = { ...point, ...options }
  const result = await editScore(source, { ...point, action, value, ...options })
  assert.deepEqual(result.focus, { stream, bar, index, head })
  return result.source
}

const breath = (s, value, options) => apply(s, 'breath', value, options)
const glide = (s, value = 'glissando', options) => apply(s, 'glissando', value, options)

async function printed(source) {
  assert.deepEqual((await check(source)).errors, [])
  const { pages: [page] } = await engrave(source)
  return (index, slot, token, role, glyph) => {
    const id = 'n:melody.1:' + index + '/m' + slot
    const anchor = page.anchors.find(a => a.a === id)
    assert.equal(anchor?.role, role, id)
    assert.ok(anchor.width > 0 && anchor.height > 0)
    assert.ok(source.split('\n')[anchor.line - 1].startsWith(token, anchor.col))
    if (glyph) assert.ok(page.svg.split('<').some(s => s.includes('href="#emm' + glyph + '"') &&
      s.includes('data-a="' + id + '"')))
    if (role === 'glissando') assert.ok(page.svg.split('<').some(s => s.startsWith('path ') &&
      s.includes('data-a="' + id + '"')))
  }
}

test('glissando is a native path with a chromatic MIDI run, breath and caesura keep the playback intact', async () => {
  const source = score("c'4 g'4 r2")
  const gliss = await glide(source)
  const comma = await breath(gliss, 'breathe')
  const pause = await breath(comma, 'caesura', { markIndex: 1 })
  assert.equal(comma, score("c'4\\glissando \\breathe g'4 r2"))
  assert.equal(pause, score("c'4\\glissando \\caesura g'4 r2"))
  const [event] = await listEvents(comma)
  assert.deepEqual(event.postMarks, [{ kind: 'glissando', value: 'glissando' }, { kind: 'breath', value: 'breathe' }])
  const mark = await printed(comma)
  mark(0, 0, '\\glissando', 'glissando')
  mark(0, 1, '\\breathe', 'articulation', 'E4CE')
  const changed = await printed(pause)
  changed(0, 1, '\\caesura', 'articulation', 'E4D1')
  const { parseMidi } = await import('../renderer/player-midi.js')
  const midi = async input => parseMidi((await playback(input)).midi)
  const base = await midi(source), run = await midi(gliss)
  assert.deepEqual(base.notes.map(n => n.key), [60, 67])
  assert.deepEqual(run.notes.map(n => n.key), [60, 61, 62, 63, 64, 65, 66, 67])
  assert.equal(run.duration, base.duration)
  assert.deepEqual((await midi(comma)).notes, run.notes)
  assert.deepEqual((await midi(pause)).notes, run.notes)
  assert.equal(await breath(pause, 'caesura'), pause)
  assert.equal(await glide(pause), pause)
  assert.equal(await breath(pause, '', { markIndex: 1 }), gliss)
  assert.equal(await glide(gliss, '', { markIndex: 0 }), source)
})

test('trill, trill endpoints and breath marks with the same SVG role retain distinct slots and focus', async () => {
  for (const [command, stop, kind] of [['\\trill', '', 'articulation'], ['\\startTrillSpan', '\\stopTrillSpan', 'trillSpan']]) {
    const source = score("c'4" + command + " g'4" + stop + ' r2')
    const pause = await breath(source, 'caesura')
    const comma = await breath(pause, 'breathe', { markIndex: 1 })
    for (const [input, token, glyph] of [[pause, 'caesura', 'E4D1'], [comma, 'breathe', 'E4CE']]) {
      const [note] = await listEvents(input)
      assert.equal(note.postMarks[0].kind, kind)
      assert.deepEqual(note.postMarks[1], { kind: 'breath', value: token })
      const mark = await printed(input)
      mark(0, 0, command, 'articulation')
      mark(0, 1, '\\' + token, 'articulation', glyph)
      await assert.rejects(breath(input, '', { markIndex: 0 }), { code: 'invalid_edit' })
      assert.equal(await breath(input, '', { markIndex: 1 }), source)
    }
    if (stop) {
      const both = await breath(pause, 'breathe', { index: 1 })
      const mark = await printed(both)
      mark(1, 1, '\\breathe', 'articulation', 'E4CE')
      assert.equal(await breath(both, '', { index: 1, markIndex: 1 }), pause)
    }
  }
})

test('chord heads, tremolo, quoted lookalikes, beams and compact note boundaries survive edits', async () => {
  const chord = "<c'-1 g'-5>4:16-.\\p"
  const source = score(chord + " g'4 r2")
  const added = await breath(source, 'breathe', { head: 1 })
  assert.equal(added, score(chord + " \\breathe g'4 r2"))
  const mark = await printed(added)
  mark(0, 5, '\\breathe', 'articulation', 'E4CE')
  assert.equal(await breath(added, '', { head: 1, markIndex: 5 }), source)
  const text = "c'8[^\"\\\\breathe \\\\glissando\""
  const compact = await breath(score(text + "g'8] r2."), 'caesura')
  assert.equal(compact, score(text + " \\caesura g'8] r2."))
  await printed(compact)
  const adjacent = await glide(score("c'4g'4 r2"))
  assert.equal(adjacent, score("c'4\\glissando g'4 r2"))
  await printed(adjacent)
  const neutral = score("c'4\\p-  \\glissando-1\\breathe g'4 r2")
  assert.equal(await glide(neutral, '', { markIndex: 1 }), score("c'4\\p-1\\breathe g'4 r2"))
  const tabbed = score("c'4\\p \t\\breathe g'4 r2")
  assert.equal(await breath(tabbed, 'caesura'), score("c'4\\p \t\\caesura g'4 r2"))
})

test('a breath stays with the last tuplet member inside or outside the closing brace', async () => {
  const notes = "\\tuplet 3/2 { c'8 d'8 e'8"
  const original = score(notes + " } g'2.")
  const inside = await breath(original, 'breathe', { index: 2 })
  assert.equal(inside, score(notes + " \\breathe } g'2."))
  for (const s of [inside, score(notes + " } \\breathe g'2.")]) {
    const result = await breath(s, 'caesura', { index: 2, markIndex: 0 })
    const mark = await printed(result)
    mark(2, 0, '\\caesura', 'articulation', 'E4D1')
    assert.equal(result, s.replace('\\breathe g', '\\caesura g').replace('\\breathe }', '\\caesura }'))
    assert.equal(await breath(result, '', { index: 2 }), original)
  }
  const gliss = await glide(original, 'glissando', { index: 2 })
  const mark = await printed(gliss)
  mark(2, 0, '\\glissando', 'glissando')
})

test('only consecutive notes in one voice are connected, including linear bar boundaries', async () => {
  const source = score("<< { c'2 g'2 } \\\\ { b2 f2 } >>")
  const gliss = await glide(source, 'glissando', { index: 2 })
  const result = await breath(gliss, 'breathe', { index: 2 })
  assert.equal(result, source.replace('b2 f2', 'b2\\glissando \\breathe f2'))
  const mark = await printed(result)
  mark(2, 0, '\\glissando', 'glissando')
  mark(2, 1, '\\breathe', 'articulation', 'E4CE')
  assert.equal((await listEvents(result))[2].voice, 2)
  assert.equal(await breath(result, '', { index: 2, markIndex: 1 }), gliss)
  await assert.rejects(glide(source, 'glissando', { index: 1 }), { code: 'invalid_edit' })
  const bars = score("c'1", "g'1")
  const across = await glide(bars)
  assert.equal(across, score("c'1\\glissando", "g'1"))
  const printedAcross = await printed(across)
  printedAcross(0, 0, '\\glissando', 'glissando')
  assert.equal(await glide(across, ''), bars)
  const reversed = bars.replace('\\melody.1 | \\melody.2 |', '\\melody.2 | \\melody.1 |')
  await assert.rejects(glide(reversed), { code: 'unsupported_edit' })
})

test('ordinary rests and the last note can breathe, invalid targets and ambiguous commands are refused', async () => {
  for (const music of ["r4 c'2.", "c'1"]) {
    const original = score(music)
    const added = await breath(original, 'breathe')
    const mark = await printed(added)
    mark(0, 0, '\\breathe', 'articulation', 'E4CE')
    assert.equal(await breath(added, ''), original)
  }
  for (const music of ["c'1", "r4 c'2.", "c'4 r4 g'2", "c'4 s4 g'2", "<c' e'>2 g'2", "c'2 <g' b'>2"])
    await assert.rejects(glide(score(music)), { code: 'invalid_edit' })
  await assert.rejects(breath(score('R1'), 'breathe'), { code: 'invalid_edit' })
  for (const command of ['\\clef alto \\breathe', '\\breathe\\caesura', '\\caesura\\caesura'])
    await assert.rejects(breath(score("c'4 " + command + " g'4 r2"), ''), { code: 'unsupported_edit' })
  await assert.rejects(glide(score("c'4\\glissando\\glissando g'4 r2"), ''), { code: 'unsupported_edit' })
  const source = score("c'4\\glissando \\breathe g'4 r2")
  for (const [action, otherSlot] of [['glissando', 1], ['breath', 0]]) {
    for (const value of ['\\breathe', false, null, undefined, 'glissando\\p', 'breathe\n'])
      await assert.rejects(apply(source, action, value), { code: 'invalid_edit' })
    for (const markIndex of [otherSlot, -1, 3, 0.1, '0', null])
      await assert.rejects(apply(source, action, '', { markIndex }), { code: 'invalid_edit' })
    await assert.rejects(apply(source, action, '', { to: point }), { code: 'invalid_edit' })
  }
})
