'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { check, engrave, playback } = require('../engine.cjs')
const { emptyScore } = require('../templates.cjs')
const { editScore } = require('../edit.cjs')

const score = (...bars) => emptyScore('empty', 'Intervalle 🎵')
  .replace('melody.1 = { R1 }', bars.map((music, i) => 'melody.' + (i + 1) + ' = { ' + music + " } % d'4~").join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
  .replaceAll('\n', '\r\n')
const modulation = (...bars) => score(...bars).replace('\\melody.2 |', '\\key g \\major \\melody.2 |')
const point = (bar = '1', index = 0, head = 0) => ({ stream: 'melody', bar, index, head })
const edit = (source, steps, semitones, end = point(), from = point()) =>
  editScore(source, { ...from, action: 'range', operation: 'interval', steps, semitones, end })
const byKey = (source, targetKey, direction, end = point(), from = point()) =>
  editScore(source, { ...from, action: 'range', operation: 'interval', targetKey, direction, end })

async function render(source) {
  assert.deepEqual((await check(source)).errors, [])
  const { parseMidi } = await import('../renderer/player-midi.js')
  const [{ midi, bar_map }, { pages: [page] }] = await Promise.all([playback(source), engrave(source)])
  const notes = parseMidi(midi, bar_map).notes.map(n => [n.key, n.time, n.end])
  const heads = page.anchors.filter(a => a.role === 'note_head')
  const ties = page.anchors.filter(a => a.role === 'tie').map(a => a.a)
  for (const { a } of heads) assert.ok(page.svg.includes('data-role="note_head" data-a="' + a + '"'))
  return { notes, heads, ties }
}

test('augmented fourth and diminished fifth sound alike but occupy different lines on the staff', async () => {
  const source = score("c'4 d'4 ef'4 e'4")
  const end = point('1', 3)
  const fourth = await edit(source, 3, 6, end)
  const fifth = await edit(source, 4, 6, end)
  assert.equal(fourth.source, score("fs'4 gs'4 a'4 as'4"))
  assert.equal(fifth.source, score("gf'4 af'4 bff'4 bf'4"))
  const a = await render(fourth.source), b = await render(fifth.source)
  assert.deepEqual(a.notes, b.notes)
  assert.deepEqual(a.notes.map(n => n[0]), [66, 68, 69, 70])
  assert.equal(a.heads.length, 4)
  assert.ok(a.heads.every((head, i) => head.top > b.heads[i].top))
  assert.equal((await edit(fifth.source, -4, -6, end)).source, source)
})

test('the selected grace group, chord, and tuplet move together with every sign preserved', async () => {
  const source = score("r4 \\grace { b16 cs'16 } <d'!-1 fs'?-3>4-.\\p \\tuplet 3/2 { g'4 a'4 b'4 }")
  const from = point('1', 1, 1), end = point('1', 4)
  const moved = await edit(source, 2, 3, end, from)
  assert.deepEqual(moved.focus, from)
  assert.equal(moved.source, score("r4 \\grace { d'16 e'16 } <f'!-1 a'?-3>4-.\\p \\tuplet 3/2 { bf'4 c''4 d''4 }"))
  const before = await render(source), after = await render(moved.source)
  assert.deepEqual(after.notes, before.notes.map(([k, t, e]) => [k + 3, t, e]))
  assert.deepEqual(after.heads.map(h => h.a), before.heads.map(h => h.a))
  assert.equal((await edit(moved.source, -2, -3, end, from)).source, source)
})

test('diatonic movement preserves alterations relative to major, minor and modal signatures', async () => {
  for (const [signature, steps, from, to] of [
    ['g \\major', 2, "fs'4 f'!4 gf'4 g'4", "a'4 af'!4 bf'4 b'4"],
    ['c \\minor', -1, "ef'4 e'!4 g'4 a'4", "d'4 ds'!4 f'4 gs'4"],
    ['c \\dorian', 2, "d'4 e'4 f'4 g'4", "f'4 gs'4 a'4 bf'4"],
    ['c \\lydian', 2, "d'4 e'4 f'4 g'4", "fs'4 g'4 af'4 b'4"],
  ]) {
    const piece = music => score(music).replace('c \\major', signature)
    const end = point('1', 3)
    const result = await edit(piece(from), steps, undefined, end)
    assert.equal(result.source, piece(to))
    await render(result.source)
    assert.equal((await edit(result.source, -steps, undefined, end)).source, piece(from))
  }
})

test('reordered tied heads inherit the initial spelling, fresh attacks follow the key change', async () => {
  const partial = modulation("r2 <d'~ a'>2", "<e' d'~>4 d'4 d'2")
  const moved = await edit(partial, 2, undefined, point('2', 2))
  assert.equal(moved.source, modulation("r2 <f'~ c''>2", "<g' f'~>4 f'4 fs'2"))
  const { notes, ties } = await render(moved.source)
  assert.deepEqual(notes, [[65, 1.25, 3.75], [72, 1.25, 2.5], [67, 2.5, 3.125], [66, 3.75, 5]])
  assert.deepEqual(ties, ['n:melody.1:1/t0', 'n:melody.2:0/t1'])
  const whole = modulation("r2 <d' a'>2~", "<a' d'>2 d'2")
  const result = await edit(whole, 2, undefined, point('2', 1))
  assert.equal(result.source, modulation("r2 <f' c''>2~", "<c'' f'>2 fs'2"))
  assert.deepEqual((await render(result.source)).notes, [[65, 1.25, 3.75], [72, 1.25, 3.75], [66, 3.75, 5]])
  await assert.rejects(edit(partial, 2, 3, point('1', 1)), /entire tie/)
  await assert.rejects(edit(partial, 2, 3, point('2', 2), point('2')), /entire tie/)
})

test('projected voice two keeps the staff key at each bar and restores global indices', async () => {
  const voices = (one, two) => '<< { ' + one + ' } \\\\ { ' + two + ' } >>'
  const piece = (a, b) => modulation(voices("c''1", a), voices("a''2 b''2", b))
  const original = piece("d'2 d'2", "d'2 d'2")
  const from = point('1', 1)
  const result = await edit(original, 2, undefined, point('2', 3), from)
  assert.deepEqual(result, { source: piece("f'2 f'2", "fs'2 fs'2"), focus: from })
  const { notes, heads } = await render(result.source)
  assert.deepEqual(notes.map(n => n[0]), [65, 72, 65, 66, 81, 66, 83])
  assert.ok(heads.some(a => a.a === 'n:melody.2:3/h0'))
  await assert.rejects(edit(original, 2, 3, point('2', 1), from), /same voice/)
})

test('zero semitones and zero steps are distinct, octave crossings keep compact heads separate', async () => {
  const source = score("b2 cs'2"), end = point('1', 1)
  const spelled = await edit(source, 1, 0, end)
  assert.equal(spelled.source, score("cf'2 df'2"))
  assert.deepEqual((await render(spelled.source)).notes, (await render(source)).notes)
  assert.equal((await edit(source, 0, 1, end)).source, score("bs2 css'2"))
  assert.equal((await edit(source, 0, -1, end)).source, score("bf2 c'2"))
  const high = await edit(source, 14, 24, end)
  assert.equal(high.source, score("b''2 cs'''2"))
  assert.equal((await edit(high.source, -14, -24, end)).source, source)
  const compact = await edit(score("<c'f'>1"), -7)
  assert.equal(compact.source, score('<c f>1'))
  assert.deepEqual((await render(compact.source)).notes.map(n => n[0]), [48, 53])
})

test('reject malformed or unplayable intervals, incomplete ties and newly merged sounding heads', async () => {
  for (const [steps, semitones] of [[15], [-15], [2, 25], [-2, -25], [2, -3], [null], ['2'], [2, '3'],
    [NaN], [1.5], [2, null], [2, 3.5], [undefined], [1, Infinity]])
    await assert.rejects(edit(score("c'1"), steps, semitones), { code: 'invalid_edit' })
  await assert.rejects(edit(score("d'2 css'2"), 0, 1, point('1', 1)), /double accidental/)
  await assert.rejects(edit(score("g''''''1"), 0, 1), /out of range/)
  await assert.rejects(edit(score('c,,,1'), -1), /out of range/)
  await assert.rejects(edit(score("<c' df'>1"), 2), /already in the chord/)
  await assert.rejects(edit(score('R1'), 2), /pitched note/)
  await assert.rejects(edit(score("c'2~ d'2"), 2, 3, point('1', 1)), /matching pitch/)
  await assert.rejects(edit(score("c'2~ \\grace { c'16 } c'2"), 2, 3, point('1', 1)), /matching pitch/)
  const ambiguous = score("d'1").replace('\\melody.1 |', '\\melody.1 | \\key g \\major \\melody.1 |')
  await assert.rejects(edit(ambiguous, 2), /local key/)
})

test('a target key moves the selected notes up, down or by the nearest interval without changing the signature', async () => {
  const source = score("r4 <c'!-1 e'?-3>4-.\\p g'4 b'4")
  const from = point('1', 1, 1), end = point('1', 2)
  const up = await byKey(source, 'g', 'up', end, from)
  const down = await byKey(source, 'g', 'down', end, from)
  assert.deepEqual(up, { source: score("r4 <g'!-1 b'?-3>4-.\\p d''4 b'4"), focus: from })
  assert.deepEqual(down, { source: score("r4 <g!-1 b?-3>4-.\\p d'4 b'4"), focus: from })
  assert.deepEqual(await byKey(source, 'g', 'closest', end, from), down)
  assert.deepEqual(await byKey(source, 'g', undefined, end, from), down)
  assert.deepEqual((await render(up.source)).notes.map(n => n[0]), [67, 71, 74, 71])
  assert.deepEqual((await render(down.source)).notes.map(n => n[0]), [55, 59, 62, 71])
})

test('the first selected bar sets the reference key even on a rest and later key changes remain intact', async () => {
  const source = modulation('R1', "g'2 fs'2")
  const end = point('2', 1)
  const fromRest = await byKey(source, 'g', 'up', end)
  assert.equal(fromRest.source, modulation('R1', "d''2 cs''2"))
  const fromNote = await byKey(source, 'c', 'closest', end, point('2'))
  assert.equal(fromNote.source, modulation('R1', "c''2 b'2"))
  const chain = modulation("r2 <d'~ a'>2", "<e' d'~>4 d'4 d'2")
  const result = await byKey(chain, 'g', 'up', point('2', 2))
  assert.equal(result.source, modulation("r2 <a'~ e''>2", "<b' a'~>4 a'4 a'2"))
  const { notes, ties } = await render(result.source)
  assert.deepEqual(notes, [[69, 1.25, 3.75], [76, 1.25, 2.5], [71, 2.5, 3.125], [69, 3.75, 5]])
  assert.deepEqual(ties, ['n:melody.1:1/t0', 'n:melody.2:0/t1'])
})

test('minor scales keep their raised leading note and enharmonic keys can respell without sounding higher', async () => {
  const end = point('1', 3)
  const minor = music => score(music).replace('c \\major', 'a \\minor')
  const source = minor("a4 b4 c'4 gs'4")
  const result = await byKey(source, 'c', 'closest', end)
  assert.equal(result.source, minor("c'4 d'4 ef'4 b'4"))
  assert.deepEqual((await render(result.source)).notes.map(n => n[0]), [60, 62, 63, 71])
  assert.equal((await byKey(source, 'as', 'up', end)).source, minor("as4 bs4 cs'4 gss'4"))
  for (const [first, target, original, respelled] of [
    ['fs', 'gf', "fs'4 as'4 cs''4 es''4", "gf'4 bf'4 df''4 f''4"],
    ['b', 'cf', "b4 ds'4 fs'4 as'4", "cf'4 ef'4 gf'4 bf'4"],
  ]) {
    const piece = music => score(music).replace('c \\major', first + ' \\major')
    const moved = await byKey(piece(original), target, 'closest', end)
    assert.equal(moved.source, piece(respelled))
    assert.deepEqual((await render(moved.source)).notes, (await render(piece(original))).notes)
  }
})

test('closest prefers ascending tritones and explicit direction distinguishes octave equivalents', async () => {
  const source = score("c'1")
  assert.equal((await byKey(source, 'fs', 'closest')).source, score("fs'1"))
  assert.equal((await byKey(source, 'gf', 'closest')).source, score("gf'1"))
  assert.equal((await byKey(source, 'gf', 'down')).source, score('gf1'))
  assert.equal((await byKey(source, 'c', 'up')).source, score("c''1"))
  assert.equal((await byKey(source, 'c', 'down')).source, score('c1'))
  await assert.rejects(byKey(source, 'c', 'closest'), /different target key/)
})

test('reject ambiguous sources, incompatible target keys and mixed key and interval requests', async () => {
  const source = score("c'1")
  for (const altered of [source.replace('\\major', '\\dorian'), source.replace('\\key c \\major ', ''),
    source.replace('\\melody.1 |', '\\melody.1 | \\key g \\major \\melody.1 |')])
    await assert.rejects(byKey(altered, 'd', 'closest'), { code: 'unsupported_edit' })
  for (const target of [null, 1, ['d'], '', 'as', 'C', 'g/major', 'gf\\minor', 'g \\bar'])
    await assert.rejects(byKey(source, target, 'up'), { code: 'invalid_edit' })
  await assert.rejects(byKey(source.replace('\\major', '\\minor'), 'cf', 'down'), { code: 'invalid_edit' })
  for (const extra of [{ direction: null }, { direction: 'sideways' }, { steps: 2 }, { semitones: 2 },
    { targetKey: undefined, direction: 'down', steps: 2, semitones: 3 }])
    await assert.rejects(editScore(source, { ...point(), action: 'range', operation: 'interval',
      end: point(), targetKey: 'g', ...extra }), { code: 'invalid_edit' })
})
