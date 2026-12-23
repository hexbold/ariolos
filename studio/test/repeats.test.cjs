'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { parse, editScore, listEvents } = require('../edit.cjs')
const { check, engrave, playback } = require('../engine.cjs')
const { editRepeat, repeatMap, checkRepeatMusic } = require('../repeats.cjs')

const notes = ["c'1", "d'1", "e'1", "f'1", "g'1", "a'1"]
function score(template = 'empty', music = notes) {
  const base = emptyScore(template, 'Volta 🎵')
  const rows = [...base.matchAll(/^([A-Za-z]+)\.1 = (.*)\{ R1 \}$/gm)]
  const definitions = music.flatMap((note, i) => rows.map(([, stream, mode], j) =>
    stream + '.' + (i + 1) + ' = ' + mode + '{ ' + (j ? 'R1' : note) + ' }'))
  return base.replace(rows.map(r => r[0]).join('\n'), definitions.join('\n'))
    .replace(/\\([A-Za-z]+)\.1 \|/g, (_, stream) => music.map((_, i) => '\\' + stream + '.' + (i + 1) + ' |').join(' '))
}
const original = score()
const snapshot = async source => ({ source, ...await parse(source) })
const apply = (context, fields) => editRepeat({ ...context, change: {
  action: 'repeat', stream: 'melody', bar: '2', index: 0, ...fields,
} })
const edit = async (source, fields) => apply(await snapshot(source), fields)

async function verify(source, played) {
  assert.deepEqual((await check(source)).errors, [])
  const { pages } = await engrave(source)
  const { midi, bar_map } = await playback(source)
  assert.deepEqual(bar_map.bars.map(b => b.n), played)
  assert.equal(bar_map.measures.length, new Set(played).size)
  return { page: pages[0], midi, bar_map }
}

test('one pair of repeat signs plays the passage twice and keeps the original note anchors', async () => {
  const context = await snapshot(original)
  assert.deepEqual([...repeatMap(context).values()], notes.map(() => ({})))
  const fields = { count: 2, end: '3' }
  const result = apply(context, fields)
  assert.equal(result.source, original.replace('\\melody.2 | \\melody.3 |', '\\repeat volta 2 { \\melody.2 | \\melody.3 | }'))
  assert.deepEqual(result.focus, { stream: 'melody', bar: '2', index: 0, head: 0 })
  const played = [1, 2, 3, 2, 3, 4, 5, 6]
  const { page, midi, bar_map } = await verify(result.source, played)
  const { parseMidi } = await import('../renderer/player-midi.js')
  assert.deepEqual(parseMidi(midi, bar_map).notes.map(n => n.key), [60, 62, 64, 62, 64, 65, 67, 69])
  assert.deepEqual(page.anchors.map(a => a.a), notes.map((_, i) => 'n:melody.' + (i + 1) + ':0/h0'))
  assert.ok(page.svg.includes('data-role="bar_line" data-a="r:0/start"'))
  assert.ok(page.svg.includes('data-role="bar_line" data-a="r:0/end"'))
  const after = await snapshot(result.source)
  const info = { start: '2', end: '3', count: 2, number: 0 }
  assert.deepEqual([...repeatMap(after).values()], [{}, info, info, {}, {}, {}])
  assert.equal(apply(after, fields).source, result.source)
  const more = apply(after, { bar: '3', count: 3 })
  assert.equal(more.source, result.source.replace('volta 2', 'volta 3'))
  const three = await verify(more.source, [1, 2, 3, 2, 3, 2, 3, 4, 5, 6])
  assert.ok(three.page.svg.includes('data-role="volta" data-a="r:0/end"'))
  assert.equal((await edit(more.source, { bar: '3', remove: true })).source, original)
})

test('both endings can span multiple measures, with one synchronous repeat in each piano assembly', async () => {
  const piano = score('piano').replace('lower.2 = { R1 }', 'lower.2 = { << { g1 } \\\\ { a4 b4 <c e>2 } >> }')
  const focus = { stream: 'lower', bar: '2', index: 3, head: 1 }
  const result = await edit(piano, { ...focus, end: '6', count: 2, endings: ['3', '5'] })
  assert.deepEqual(result.focus, focus)
  for (const stream of ['upper', 'lower']) {
    const ref = n => '\\' + stream + '.' + n + ' |'
    assert.ok(result.source.includes('\\repeat volta 2 { ' + ref(2) + ' } \\alternative { { ' +
      ref(3) + ' ' + ref(4) + ' } { ' + ref(5) + ' ' + ref(6) + ' } }'))
  }
  const { page } = await verify(result.source, [1, 2, 3, 4, 2, 5, 6])
  assert.ok(page.svg.includes('data-role="volta" data-a="r:0/e0"'))
  assert.ok(page.svg.includes('data-role="volta" data-a="r:0/e1"'))
  assert.ok(page.svg.includes('data-role="bar_line" data-a="r:0/e0/end"'))
  assert.ok(page.anchors.some(a => a.a === 'n:lower.2:3/h1'))
  const after = await snapshot(result.source)
  const info = { start: '2', end: '6', count: 2, number: 0, endings: ['3', '5'] }
  assert.deepEqual([...repeatMap(after).values()], [{}, info, info, info, info, info])
  const more = apply(after, { stream: 'upper', bar: '5', count: 3 })
  assert.equal(more.source, result.source.replaceAll('volta 2', 'volta 3'))
  await verify(more.source, [1, 2, 3, 4, 2, 3, 4, 2, 5, 6])
  const plain = apply(after, { stream: 'upper', bar: '6', endings: [] })
  assert.ok(!plain.source.includes('\\alternative'))
  await verify(plain.source, [1, 2, 3, 4, 5, 6, 2, 3, 4, 5, 6])
  assert.equal(apply(after, { stream: 'upper', bar: '4', remove: true }).source, piano)
})

test('change the range and the start of either ending while keeping neighboring repeats independent', async () => {
  const first = await edit(original, { bar: '1', end: '1' })
  const second = await edit(first.source, { bar: '3', count: 2, end: '6', endings: ['5', '6'] })
  const adj = await edit(second.source, { bar: '4', start: '2', end: '5', endings: ['3', '4'] })
  const context = await snapshot(adj.source)
  const ranges = repeatMap(context)
  assert.deepEqual(ranges.get('1'), { start: '1', end: '1', count: 2, number: 0 })
  assert.deepEqual(ranges.get('5'), { start: '2', end: '5', count: 2, number: 1, endings: ['3', '4'] })
  const { page } = await verify(adj.source, [1, 1, 2, 3, 2, 4, 5, 6])
  assert.ok(!page.svg.includes('data-a="r:0/start"'))
  assert.ok(page.svg.includes('data-a="r:1/e0"'))
  assert.throws(() => apply(context, { bar: '2', start: '1' }), /overlaps another repeat/)
  assert.throws(() => apply(context, { bar: '1', end: '2' }), /overlaps another repeat/)
  assert.equal(apply(context, { bar: '3', remove: true }).source, first.source)
  const later = apply(context, { bar: '1', remove: true })
  assert.equal(repeatMap(await snapshot(later.source)).get('4').number, 0)
  assert.equal((await edit(later.source, { bar: '5', remove: true })).source, original)
})

test('comments, quoted references, spacing, changing meter, tempo and rehearsal labels survive both endings', async () => {
  const source = original
    .replace('melody = {', '% 🎹 \\repeat volta 6 { \\melody.2 | }\nmelody = {')
    .replace('\\tempo 4 = 96', '\\tempo "\\\\repeat volta 3 { | }" 4 = 96')
    .replace('\\melody.2 |', '\\sectionLabel "A" \\melody.2  |')
    .replace('\\melody.3 |', '% \\alternative { \\melody.3 | }\n  \\time 2/2 \\melody.3 |')
    .replace('\\melody.4 |', ' % 🎵 \\melody.1 | }\n  \\tempo 4=89 \\melody.4 |')
    .replace('\\melody.5 |', '\n   \\sectionLabel "B" \\melody.5 |')
    .replaceAll('\n', '\r\n')
  const { source: grouped } = await edit(source, { end: '5', endings: ['4', '5'] })
  await verify(grouped, [1, 2, 3, 4, 2, 3, 5, 6])
  assert.equal((await edit(grouped, { bar: '4', remove: true })).source, source)
  const spaced = grouped.replace('\\repeat volta 2 {', '\\repeat\tvolta  2\t{')
  const adjusted = await edit(spaced, { count: 3 })
  assert.equal(adjusted.source, spaced.replace('volta  2\t{', 'volta  3\t{'))
  const resized = await edit(adjusted.source, { end: '6', endings: ['3', '5'] })
  await verify(resized.source, [1, 2, 3, 4, 2, 3, 4, 2, 5, 6])
  assert.equal((await edit(resized.source, { remove: true })).source, source)
})

test('repeat the pickup or all parts of an ensemble, including the drum staff', async () => {
  const pickup = original.replace('melody.1 =', "melody.0 = { b4 }\nmelody.1 =")
    .replace('\\melody.1 |', '\\partial 4 \\melody.0 | \\melody.1 |')
  const start = await edit(pickup, { bar: '0', end: '1' })
  assert.ok(start.source.includes('\\partial 4 \\repeat volta 2 { \\melody.0 | \\melody.1 | }'))
  await verify(start.source, [0, 1, 0, 1, 2, 3, 4, 5, 6])
  assert.equal((await edit(start.source, { bar: '0', remove: true })).source, pickup)
  const jazz = score('jazz', notes.slice(0, 3))
  const band = await edit(jazz, { stream: 'tenorSax', bar: '1', end: '3', endings: ['2', '3'] })
  assert.equal(band.source.match(/\\repeat volta 2 /g).length, 6)
  assert.ok(band.source.includes('\\repeat volta 2 { \\drumPart.1 | }'))
  await verify(band.source, [1, 2, 1, 3])
  assert.equal((await edit(band.source, { stream: 'bassPart', remove: true })).source, jazz)
})

test('resizing keeps commands inside the opening, with written clef context through both endings', async () => {
  const source = original
    .replace('\\melody.2 |', '\\repeat  volta\t2 { \\tempo 4 = 120 \\melody.2 | }')
    .replace('\\melody.4 |', '\\clef bass \\melody.4 |')
  const change = { action: 'repeat', stream: 'melody', bar: '2', index: 0, end: '5', count: 3, endings: ['4', '5'] }
  const result = await editScore(source, change)
  assert.ok(result.source.includes('\\repeat  volta\t3 { \\tempo 4 = 120 \\melody.2 | \\melody.3 | }'))
  await verify(result.source, [1, 2, 3, 4, 2, 3, 4, 2, 3, 5, 6])
  const events = await listEvents(result.source)
  assert.deepEqual(events.map(e => e.clef), ['treble', 'treble', 'treble', 'bass', 'bass', 'bass'])
  assert.deepEqual(events[4].repeat, { start: '2', end: '5', count: 3, number: 0, endings: ['4', '5'] })
  const restored = await editScore(result.source, { ...change, end: '2', count: 2, endings: [] })
  assert.equal(restored.source, source)
})

test('a jump cannot redirect a tie or separate the ends of a line, even in a second voice', async () => {
  for (const [left, right] of [
    ["c'1~", "c'1"], ["<c'~ e'>1", "<c' g'>1"], ["c'1(", "d'1)"], ["c'1\\(", "d'1\\)"],
    ["c'1\\<", "d'1\\f"], ["c'1\\>", "d'1\\!"], ["c'1\\sustainOn", "d'1\\sustainOff"],
    ["c'1\\startTrillSpan", "d'1\\stopTrillSpan"], ["c'1\\glissando", "d'1"],
    ["<< { e'1 } \\\\ { c1~ } >>", "<< { f'1 } \\\\ { c1 } >>"],
  ]) {
    const context = await snapshot(score('empty', [notes[0], left, right, ...notes.slice(3)]))
    for (const fields of [{ end: '2' }, { bar: '3', end: '4' }, { end: '5', endings: ['3', '4'] },
      { bar: '1', end: '4', endings: ['2', '3'] }]) {
      assert.throws(() => apply(context, fields), /crosses a repeat boundary/, left)
    }
    assert.ok(apply(context, { end: '3' }).source.includes('\\repeat volta 2'))
  }
  const inside = score('empty', ["a'1", "c'1\\p(\\<", "d'1)\\f", "e'1"])
  await verify((await edit(inside, { end: '3' })).source, [1, 2, 3, 2, 3, 4])
})

test('reject ambiguous references, nested or asymmetric repeats and unverified wrapper tokens', async () => {
  const piano = score('piano')
  const one = piano.replace('\\upper.2 |', '\\repeat volta 2 { \\upper.2 | }')
  for (const source of [
    one,
    one.replace('\\lower.2 |', '\\repeat volta 3 { \\lower.2 | }'),
    one.replace('\\lower.3 |', '\\repeat volta 2 { \\lower.3 | }'),
    original.replace('\\melody.2 |', '\\melody.1 |'),
    original.replace('\\melody.2 |', '\\repeat unfold 2 { \\melody.2 | }'),
    original.replace('\\melody.2 | \\melody.3 | \\melody.4 |',
      '\\repeat volta 2 { \\melody.2 | \\repeat volta 2 { \\melody.3 | } \\melody.4 | }'),
  ]) {
    const context = await snapshot(source)
    assert.equal(repeatMap(context).size, 0)
    assert.throws(() => checkRepeatMusic(context), { code: 'unsupported_edit' })
    assert.throws(() => apply(context, { stream: context.model.streams[0], end: '3' }), { code: 'unsupported_edit' })
  }
  const grouped = (await edit(original, { end: '4' })).source
  const context = await snapshot(grouped)
  for (const bad of [{ locations: new Map() }, { source: grouped.replace('volta 2', 'volta 3') },
    { source: grouped.replace('\\melody.2 |', '\\melody.1 |') }]) {
    assert.throws(() => apply({ ...context, ...bad }, { remove: true }), { code: 'unsupported_edit' })
  }
})

test('a later note edit checks every repeat start, exit and ending on the candidate music', async () => {
  const plain = score('empty', Array(10).fill("c'1"))
  const first = await edit(plain, { end: '3' })
  const { source } = await edit(first.source, { bar: '5', end: '9', endings: ['7', '8'] })
  const tie = n => source.replace('melody.' + n + " = { c'1 }", 'melody.' + n + " = { c'1~ }")
  for (const n of [1, 3, 4, 6, 7, 9]) {
    const candidate = await snapshot(tie(n))
    assert.throws(() => checkRepeatMusic(candidate), /crosses a repeat boundary/, 'tie after bar ' + n)
    await assert.rejects(editScore(source, { action: 'tie', stream: 'melody', bar: String(n), index: 0 }),
      /crosses a repeat boundary/)
  }
  for (const n of [2, 5, 8]) {
    const candidate = await snapshot(tie(n))
    assert.doesNotThrow(() => checkRepeatMusic(candidate))
    const result = await editScore(source, { action: 'tie', stream: 'melody', bar: String(n), index: 0 })
    assert.equal(result.source, tie(n))
  }
  const candidate = await snapshot(source.replace("melody.7 = { c'1 }", "melody.7 = { c'1( }")
    .replace("melody.8 = { c'1 }", "melody.8 = { c'1) }"))
  assert.throws(() => checkRepeatMusic(candidate), /crosses a repeat boundary/)
})

test('candidate playback limits apply to the sum of all repeats, including newly inserted notes', async () => {
  for (const [bars, music] of [[102, 'R1'], [6, Array(128).fill("c'128").join(' ')]]) {
    const plain = score('empty', Array(bars).fill(music))
    const marked = plain.replace('\\melody.1 |', '\\repeat volta 999 { \\melody.1 |')
      .replace('\\melody.' + (bars / 2) + ' |', '$& } \\repeat volta 999 {')
      .replace('\\melody.' + bars + ' |', '$& }')
    const candidate = await snapshot(marked)
    assert.throws(() => checkRepeatMusic(candidate), /playback too long/)
  }
})

test('validate inclusive bounds, ordered endings, count, selection and expanded playback length', async () => {
  const context = await snapshot(original)
  for (const fields of [{ end: 3 }, { end: '1' }, { end: '9' }, { start: '0' }, { count: 1 }, { count: 1000 },
    { count: '2' }, { count: 2.5 }, { count: NaN }, { remove: true }, { remove: 'yes' }, { head: 1 },
    { index: -1 }, { endings: '3,4' }, { endings: [3, 4] }, { endings: ['2', '4'] }, { endings: ['3'] },
    { endings: ['4', '3'] }, { endings: ['3', '3'] }, { endings: ['4', '6'] }, { endings: ['3', '4', '5'] }])
    assert.throws(() => apply(context, { end: '5', ...fields }), { code: 'invalid_edit' })
  assert.throws(() => apply(context, { remove: true }), /no repeat/)
  const many = await snapshot(score('empty', Array(101).fill('R1')))
  assert.throws(() => apply(many, { bar: '1', end: '101', count: 999 }), /playback too long/)
})
