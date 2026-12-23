'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { parse, editScore, listEvents } = require('../edit.cjs')
const { barlineMap, editBarline } = require('../barlines.cjs')
const { check, engrave, playback } = require('../engine.cjs')
const { parseMidi } = require('../renderer/player-midi.js')
const { repeatMap } = require('../repeats.cjs')

const notes = ["c'1", "d'1", "e'1", "f'1", "g'1", "a'1", "b'1", "c''1", "d''1", "e''1"]
function piano(length = 10) {
  const music = notes.slice(0, length)
  return emptyScore('piano', 'Volten 🎵')
    .replace('upper.1 = { R1 }\nlower.1 = { R1 }', music.flatMap((note, i) =>
      ['upper.' + (i + 1) + ' = { ' + note + ' }', 'lower.' + (i + 1) + ' = { R1 }']).join('\n'))
    .replaceAll(/\\(upper|lower)\.1 \|/g, (_, stream) =>
      music.map((_, i) => '\\' + stream + '.' + (i + 1) + ' |').join(' '))
}
const focus = bar => ({ stream: 'lower', bar, index: 0, head: 0 })
const snapshot = async source => ({ source, ...await parse(source) })
const repeat = async (source, bar = '3', end = '8', endings = ['5', '7']) =>
  (await editScore(source, { ...focus(bar), action: 'repeat', end, endings })).source
const set = (source, bar, value) => editScore(source, { ...focus(bar), action: 'barline', value })
const after = (source, bar, value) => source.replaceAll('.' + bar + ' |', '$& \\bar "' + value + '"')
const protectedEdit = { code: 'unsupported_edit' }

async function rendered(source) {
  const [status, { pages }, audio, events, context] = await Promise.all([
    check(source), engrave(source), playback(source), listEvents(source), snapshot(source),
  ])
  assert.deepEqual(status.errors, [])
  const map = barlineMap(context)
  const repeats = repeatMap(context)
  for (const event of events) {
    assert.deepEqual(event.barline, map.get(event.bar))
    assert.deepEqual(event.repeat, repeats.get(event.bar))
  }
  const svg = pages.map(page => page.svg).join('\n')
  const signs = [...svg.matchAll(/data-a="(r:\d+\/[^"]+)"/g)].map(m => m[1]).sort()
  const paths = [...svg.matchAll(/<path d="([^"]+)" stroke-width="([\d.]+)" data-role="bar_line" data-a="m:(\d+)\/bar"\/>/g)]
  // Two staves plus their connecting stroke. A double stroke has two
  // subpaths of equal weight, the final stroke has a heavier second path.
  for (const [bar, { value }] of map) {
    const widths = paths.filter(m => m[3] === bar).flatMap(m => Array(m[1].match(/M/g).length).fill(+m[2]))
    assert.equal(widths.length, value ? 6 : 3, 'bar ' + bar)
    assert.equal(widths.filter(w => w > Math.min(...widths)).length, value === '|.' ? 3 : 0)
  }
  return { map, repeats, signs, audio }
}

test('ordinary borders within and outside each branch preserve every jump and sounding note', async () => {
  const source = await repeat(piano())
  const before = await rendered(source)
  assert.deepEqual([...before.map.keys()], ['1', '3', '5', '7', '8', '9', '10'])
  assert.deepEqual(before.audio.bar_map.bars.map(b => b.n), [1, 2, 3, 4, 5, 6, 3, 4, 7, 8, 9, 10])
  assert.deepEqual(parseMidi(before.audio.midi).notes.map(n => n.key), [60, 62, 64, 65, 67, 69, 64, 65, 71, 72, 74, 76])
  for (const bar of ['1', '3', '5', '7', '9']) {
    const double = await set(source, bar, '||')
    assert.deepEqual(double, { source: after(source, bar, '||'), focus: focus(bar) })
    assert.deepEqual(await set(double.source, bar, '||'), double)
    const final = await set(double.source, bar, '|.')
    assert.deepEqual(final, { source: after(source, bar, '|.'), focus: focus(bar) })
    for (const [result, value] of [[double, '||'], [final, '|.']]) {
      const { map, repeats, signs, audio } = await rendered(result.source)
      assert.equal(map.get(bar).value, value)
      assert.deepEqual(repeats, before.repeats)
      assert.deepEqual(signs, before.signs)
      assert.deepEqual(audio, before.audio)
    }
    assert.deepEqual(await set(final.source, bar, ''), { source, focus: focus(bar) })
  }
  for (const bar of ['2', '4', '6']) for (const value of ['', '||', '|.'])
    await assert.rejects(set(source, bar, value), protectedEdit)
})

test('the last ending exits outside the repeat braces, even at the end of the piece', async () => {
  for (const length of [8, 10]) {
    const plain = piano(length).replaceAll(' \\bar "|."', '')
    const source = await repeat(plain)
    const before = await rendered(source)
    assert.equal(before.map.get('8').value, '')
    const double = await set(source, '8', '||')
    assert.equal(double.source, source.replaceAll('.8 | } }', '.8 | } } \\bar "||"'))
    const final = await set(double.source, '8', '|.')
    assert.equal(final.source, source.replaceAll('.8 | } }', '.8 | } } \\bar "|."'))
    if (length === 8) assert.equal(final.source, await repeat(piano(8)))
    for (const result of [double, final]) {
      const { signs, audio } = await rendered(result.source)
      assert.deepEqual(signs, before.signs)
      assert.deepEqual(audio, before.audio)
    }
    assert.equal((await set(final.source, '8', '')).source, source)
    const updated = await editScore(double.source, { ...focus('5'), action: 'repeat', count: 3 })
    assert.equal(updated.source, double.source.replaceAll('volta 2', 'volta 3'))
    const third = await rendered(updated.source)
    assert.equal(third.map.get('8').value, '||')
    assert.deepEqual(third.audio.bar_map.bars.map(b => b.n),
      [1, 2, 3, 4, 5, 6, 3, 4, 5, 6, 3, 4, 7, 8, ...(length === 10 ? [9, 10] : [])])
    const removed = await editScore(updated.source, { ...focus('8'), action: 'repeat', remove: true })
    assert.equal(removed.source, after(plain, '8', '||'))
  }
})

test('simple and adjoining repeats own both of their jump signs', async () => {
  const simple = await repeat(piano(), '3', '8', [])
  const before = await rendered(simple)
  assert.deepEqual([...before.map.keys()], ['1', '3', '4', '5', '6', '7', '9', '10'])
  const double = await set(simple, '7', '||')
  const inner = await rendered(double.source)
  assert.equal(double.source, after(simple, '7', '||'))
  assert.deepEqual(inner.audio, before.audio)
  assert.deepEqual(inner.signs, before.signs)
  assert.equal((await set(double.source, '7', '')).source, simple)
  for (const bar of ['2', '8']) await assert.rejects(set(simple, bar, '||'), protectedEdit)
  const adjacent = await repeat(await repeat(piano()), '9', '10', [])
  const { map } = await rendered(adjacent)
  assert.deepEqual([...map.keys()], ['1', '3', '5', '7', '9'])
  for (const bar of ['8', '10']) await assert.rejects(set(adjacent, bar, ''), protectedEdit)
  const atStart = await repeat(piano(), '1', '10', [])
  const changed = await set(atStart, '1', '|.')
  assert.equal(changed.source, after(atStart, '1', '|.'))
  assert.equal((await rendered(changed.source)).map.get('1').value, '|.')
  await assert.rejects(set(changed.source, '10', '||'), protectedEdit)
})

test('moving a repeat onto an edited border preserves the hidden command until removal', async () => {
  const plain = piano()
  const original = await repeat(plain)
  const double = await set(original, '3', '||')
  const shifted = await editScore(double.source, { ...focus('3'), action: 'repeat', start: '4' })
  assert.equal(shifted.source, await repeat(after(plain, '3', '||'), '4'))
  const { map, signs } = await rendered(shifted.source)
  assert.ok(!map.has('3'))
  assert.ok(signs.includes('r:0/start'))
  await assert.rejects(set(shifted.source, '3', ''), protectedEdit)
  const removed = await editScore(shifted.source, { ...focus('4'), action: 'repeat', remove: true })
  assert.equal(removed.source, after(plain, '3', '||'))
  assert.equal((await rendered(removed.source)).map.get('3').value, '||')
})

test('comments, literal labels, settings and spacing survive changes within and after a volta', async () => {
  const source = (await repeat(piano()))
    .replace('\\upper.3 |', '\\upper.3 | % \\bar "|." } }\n  \\tempo 4 = 90')
    .replace('\\upper.5 |', '\\upper.5 | \\bar  \t"||" % \\bar "|."\n  ')
    .replace('\\lower.5 |', '\\lower.5 |\\bar"||"')
    .replaceAll('8 | } }', '8 | % } } \\bar "||" 🎵\n   } }')
    .replace('\\upper.9 |', '\\sectionLabel "Più \\\"dolce\\\" 50% \\\\bar" \\upper.9 |')
    .replaceAll('\n', '\r\n')
  const before = await rendered(source)
  const exit = await set(source, '8', '||')
  assert.equal(exit.source, source.replaceAll('   } } ', '   } } \\bar "||" '))
  const body = await set(exit.source, '3', '|.')
  assert.equal(body.source, after(exit.source, '3', '|.'))
  const ending = await set(body.source, '5', '|.')
  assert.equal(ending.source, body.source.replace('\\bar  \t"||"', '\\bar  \t"|."').replace('\\bar"||"', '\\bar"|."'))
  const { audio, signs } = await rendered(ending.source)
  assert.deepEqual(audio, before.audio)
  assert.deepEqual(signs, before.signs)
  let restored = ending.source
  for (const [bar, value] of [['5', '||'], ['3', ''], ['8', '']])
    restored = (await set(restored, bar, value)).source
  assert.equal(restored, source)
})

test('unmatched wrappers, stale locations and conflicting commands never receive a guessed address', async () => {
  const source = await repeat(piano())
  const mixed = source.replace('\\upper.3 |', '\\upper.3 | \\bar "||"')
  for (const malformed of [mixed, mixed.replace('\\lower.3 |', '\\lower.3 | \\bar "|."'),
    source.replaceAll('.3 |', '.3 | \\bar "||" \\bar "||"'), after(source, '3', ':|.'),
    source.replace('volta 2', 'volta 3')]) {
    assert.ok(!barlineMap(await snapshot(malformed)).has('3'))
    await assert.rejects(set(malformed, '3', '|.'), protectedEdit)
  }
  const ctx = await snapshot(after(source, '3', '||'))
  assert.deepEqual(barlineMap({ ...ctx, assemblies: null }), barlineMap(ctx))
  assert.equal(barlineMap({ ...ctx, locations: new Map() }).size, 0)
  assert.throws(() => editBarline({ ...ctx, source: after(source, '3', '|.'),
    change: { ...focus('3'), action: 'barline', value: '' } }), protectedEdit)
})
