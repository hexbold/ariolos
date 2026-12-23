'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { check, engrave, playback } = require('../engine.cjs')
const { emptyScore } = require('../templates.cjs')
const { parse, editScore, listEvents } = require('../edit.cjs')
const { canSetClefs, clefMap } = require('../clefs.cjs')
const { linearAssemblies } = require('../assembly.cjs')
const { repeatAssemblies } = require('../repeat-assemblies.cjs')

const score = (...bars) => emptyScore('empty', 'Étude')
  .replace('melody.1 = { R1 }', '% 🎵 \\clef alto\n' +
    bars.map((music, i) => 'melody.' + (i + 1) + ' = { ' + music + ' }').join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' ')).replaceAll('\n', '\r\n')
const edit = (source, index, value, extra) => editScore(source, {
  action: 'clef', stream: 'melody', bar: '1', index, value, ...extra,
})
const changes = async source => (await listEvents(source)).map(e => e.clefChange)

async function signs(source) {
  assert.deepEqual((await check(source)).errors, [])
  const { svg } = (await engrave(source)).pages[0]
  return Array.from(svg.matchAll(/data-role="clef" data-a="([^"]+)"/g), m => m[1])
}

test('the first event edits the mandatory initial clef, even on a whole-bar rest', async () => {
  const original = score('R1')
  const result = await edit(original, 0, 'bass_8')
  assert.equal(result.source, original.replace('\\clef treble', '\\clef "bass_8"'))
  assert.deepEqual(result.focus, { stream: 'melody', bar: '1', index: 0, head: 0 })
  assert.deepEqual(await changes(result.source), [{ value: 'bass_8', placement: 'initial', removable: false }])
  assert.deepEqual(await signs(result.source), ['m:1/clef@0'])
  await assert.rejects(edit(result.source, 0, ''), /initial clef/)
})

test('every supported clef engraves at the selected note without changing the note data or playback', async () => {
  const source = score('c4 d4 e4 f4')
  const midi = (await playback(source)).midi
  for (const value of [
    'treble', 'bass', 'alto', 'tenor', 'soprano', 'mezzosoprano', 'baritone', 'varbaritone',
    'subbass', 'french', 'treble_8', 'treble^8', 'bass_8', 'bass^8', 'percussion',
  ]) {
    const original = value === 'treble' ? source.replace('\\clef treble', '\\clef bass') : source
    const result = await edit(original, 2, value)
    const spelling = /[_^]/.test(value) ? '"' + value + '"' : value
    assert.equal(result.source, original.replace('d4 e4', 'd4 \\clef ' + spelling + ' e4'))
    assert.deepEqual(await signs(result.source), ['m:1/clef@0', 'm:1/clef@0.0'])
    assert.deepEqual((await playback(result.source)).midi, midi)
    const events = await listEvents(result.source)
    assert.deepEqual(events[2].clefChange, { value, placement: 'inline', removable: true })
    assert.equal(events[3].clef, value)
    assert.equal(events[3].clefChange, undefined)
    assert.equal((await edit(result.source, 2, '')).source, original)
  }
})

test('a change at beat one belongs to the assembly and persists into the following bar', async () => {
  const original = score("c'2 d'2", 'R1', 'c1').replace('\\melody.1 | ',
    '\\melody.1 | % \\clef bass \\melody.2 | 🎼\r\n  \\key af \\major \\tempo 4 = 90 ')
  const where = { bar: '2' }
  const result = await edit(original, 0, 'bass', where)
  assert.equal(result.source, original.replace('90 \\melody.2', '90 \\clef bass \\melody.2'))
  const events = await listEvents(result.source)
  assert.deepEqual(events.map(e => e.clef), ['treble', 'treble', 'bass', 'bass'])
  assert.deepEqual(events[2].clefChange, { value: 'bass', placement: 'bar', removable: true })
  assert.equal(events[3].clefChange, undefined)
  assert.deepEqual(await signs(result.source), ['m:1/clef@0', 'm:2/clef@0'])
  const tenor = await edit(result.source, 0, 'tenor', where)
  assert.equal(tenor.source, original.replace('90 \\melody.2', '90 \\clef tenor \\melody.2'))
  assert.equal((await edit(tenor.source, 0, '', where)).source, original)
})

test('a pickup owns the initial clef, while the first full measure can have a removable change', async () => {
  const original = score('c4', 'R1').replaceAll('melody.1', 'melody.0').replaceAll('melody.2', 'melody.1')
    .replace('\\melody.0 |', '\\partial 4 \\melody.0 |')
  const changed = await edit(original, 0, 'bass')
  assert.equal(changed.source, original.replace('\\melody.1 |', '\\clef bass \\melody.1 |'))
  assert.deepEqual((await changes(changed.source)).map(c => c.placement), ['initial', 'bar'])
  await signs(changed.source)
  await assert.rejects(edit(original, 0, '', { bar: '0' }), /initial clef/)
  assert.equal((await edit(changed.source, 0, '')).source, original)
})

test('preserve quoted lookalikes, spacing, other clefs, and the selected chord head', async () => {
  const original = score('c4^"\\\\clef bass" \\clef\t"bass" <  d-2 f  >4\\p \\clef alto r4 e4')
  const result = await edit(original, 1, 'tenor', { head: 1 })
  assert.equal(result.source, original.replace('\\clef\t"bass"', '\\clef\t"tenor"'))
  assert.equal(result.focus.head, 1)
  assert.deepEqual(await signs(result.source), ['m:1/clef@0', 'm:1/clef@0.0', 'm:1/clef@0.1'])
  const cleared = await edit(result.source, 1, '')
  assert.equal(cleared.source, original.replace('\\clef\t"bass" ', ''))
  const bass = await edit(cleared.source, 1, 'bass', { head: 1 })
  assert.equal(bass.source, cleared.source.replace('<  d', '\\clef bass <  d'))
  const rest = await edit(bass.source, 2, 'soprano')
  assert.equal(rest.source, bass.source.replace('\\clef alto r4', '\\clef soprano r4'))
  await signs(rest.source)
  const compact = await edit(score('c4\\p\\clef "bass"d4 e4 f4'), 1, '')
  assert.equal(compact.source, score('c4\\p d4 e4 f4'))
  await signs(compact.source)
})

test('a change before the first tuplet note goes outside the group, with no change to other commands', async () => {
  const original = score('c4 \\tuplet 3/2 { d8 e8 f8 } \\ottava #1 g4 \\ottava #0 a4')
  const result = await edit(original, 1, 'bass')
  assert.equal(result.source, original.replace('\\tuplet', '\\clef bass \\tuplet'))
  assert.equal((await edit(result.source, 1, '')).source, original)
  assert.equal((await changes(result.source))[1].value, 'bass')
  await assert.rejects(edit(original, 2, 'tenor'), /first note of the tuplet/)
  const after = await edit(result.source, 4, 'tenor')
  assert.equal(after.source, result.source.replace('#1 g4', '#1 \\clef tenor g4'))
  await signs(after.source)
  assert.equal((await edit(after.source, 4, '')).source, result.source)
})

test('the other staff stays unchanged, and simultaneous music cannot receive an isolated clef', async () => {
  const original = emptyScore('piano', 'Piano').replaceAll('R1', 'c4 d4 e4 f4')
  const result = await edit(original, 1, 'tenor', { stream: 'lower' })
  assert.equal(result.source, original.replace('lower.1 = { c4 ', 'lower.1 = { c4 \\clef tenor '))
  assert.deepEqual((await listEvents(result.source)).filter(e => e.stream === 'upper').map(e => e.clef),
    ['treble', 'treble', 'treble', 'treble'])
  await signs(result.source)
  const voices = score('<< { c2 d2 } \\\\ { e1 } >>')
  for (const index of [0, 1, 2]) await assert.rejects(edit(voices, index, 'bass'), { code: 'unsupported_edit' })
})

test('duplicate changes at one onset cannot steal later inline clef identities', async () => {
  const original = score('c4 \\clef bass \\clef tenor d4 \\clef alto e4 f4')
  assert.deepEqual(await signs(original), ['m:1/clef@0', 'm:1/clef@0.0', 'm:1/clef@0.1'])
  assert.deepEqual((await changes(original)).slice(1), [undefined, undefined, undefined])
  for (const value of ['bass', '']) await assert.rejects(edit(original, 1, value), { code: 'unsupported_edit' })
  for (const value of [undefined, null, false, 'violin', '"bass"', 'bass_15', 'bass c4', 'bass\n\\key f \\major']) {
    await assert.rejects(edit(original, 2, value), { code: 'invalid_edit' })
  }
})

test('a repeated passage and its two endings keep independent clef positions and the original playback', async () => {
  const source = score('c1', 'd4 e4 f4 g4', 'a1', 'R1', 'g1').replace(
    '\\melody.2 | \\melody.3 | \\melody.4 |',
    '\\repeat volta 2 { \\melody.2 | } \\alternative { { % 🎵 } { \\clef alto \\melody.4 |\r\n' +
    '    \\tempo 4 = 72 \\melody.3 | } { \\melody.4 | } }')
  const context = { source, ...await parse(source), assemblies: null }
  assert.equal(linearAssemblies(context), null)
  assert.equal(canSetClefs(context), true)
  assert.equal(canSetClefs(context, 'melody'), true)
  assert.equal(canSetClefs(context, 'unknown'), false)
  const rows = repeatAssemblies(context).get('melody')
  for (const [i, row] of rows.entries()) assert.ok(source.startsWith('\\melody.' + (i + 1) + ' |', row.end))
  const { midi, bar_map } = await playback(source)
  assert.deepEqual(bar_map.bars.map(b => b.n), [1, 2, 3, 2, 4, 5])
  const steps = [
    ['2', 0, 'bass', '{ \\melody.2 |', '{ \\clef bass \\melody.2 |'],
    ['2', 2, 'tenor', 'e4 f4', 'e4 \\clef tenor f4'],
    ['3', 0, 'alto', '72 \\melody.3 |', '72 \\clef alto \\melody.3 |'],
    ['4', 0, 'treble', '{ \\melody.4 |', '{ \\clef treble \\melody.4 |'],
    ['5', 0, 'bass', '} \\melody.5 |', '} \\clef bass \\melody.5 |'],
  ]
  let current = source
  for (const [bar, index, value, before, after] of steps) {
    const result = await edit(current, index, value, { bar })
    assert.deepEqual(result.focus, { stream: 'melody', bar, index, head: 0 })
    assert.equal(result.source, current.replace(before, after))
    current = result.source
  }
  const events = await listEvents(current)
  assert.ok(events.every(e => e.canSetClef))
  assert.deepEqual(events.map(e => e.clef),
    ['treble', 'bass', 'bass', 'tenor', 'tenor', 'alto', 'treble', 'bass'])
  assert.deepEqual((await changes(current)).filter(Boolean).map(c => c.placement),
    ['initial', 'bar', 'inline', 'bar', 'bar', 'bar'])
  assert.deepEqual((await signs(current)).sort(),
    ['m:1/clef@0', 'm:2/clef@0', 'm:2/clef@0.0', 'm:3/clef@0', 'm:4/clef@0', 'm:5/clef@0'])
  const changed = await playback(current)
  assert.deepEqual(changed.midi, midi)
  assert.deepEqual(changed.bar_map, bar_map)
  const replacement = await edit(current, 0, 'bass_8', { bar: '3' })
  assert.equal(replacement.source, current.replace('72 \\clef alto', '72 \\clef "bass_8"'))
  current = replacement.source
  for (const [bar, index] of steps.reverse()) current = (await edit(current, index, '', { bar })).source
  assert.equal(current, source)
})

test('a whole-score volta still locates the initial clef of each piano staff', async () => {
  const source = emptyScore('piano', 'Studio').replaceAll('R1', 'c2 g2')
    .replace(/\\(upper|lower)\.1 \|/g, '\\repeat volta 2 { $& }')
  const context = { source, ...await parse(source) }
  assert.equal(canSetClefs(context, 'upper'), true)
  assert.equal(canSetClefs(context, 'lower'), true)
  const staff = { stream: 'lower' }
  const change = await edit(source, 0, 'tenor', staff)
  assert.equal(change.source, source.replace('\\clef bass', '\\clef tenor'))
  const result = await edit(change.source, 1, 'treble', staff)
  assert.equal(result.source, change.source.replace('lower.1 = { c2 ', 'lower.1 = { c2 \\clef treble '))
  assert.deepEqual((await listEvents(result.source)).map(e => e.clef), ['treble', 'treble', 'tenor', 'treble'])
  assert.ok((await signs(result.source)).includes('m:1/clef@1.0'))
  assert.deepEqual((await playback(result.source)).midi, (await playback(source)).midi)
  await assert.rejects(edit(result.source, 0, '', staff), /initial clef/)
})

test('ambiguous repeat wrappers and mismatched native positions keep clefs read-only', async () => {
  const base = score('c2 d2', 'e1', 'f1')
  for (const source of [
    base.replace('\\melody.2 |', '\\repeat unfold 2 { \\melody.2 | }'),
    base.replace('\\melody.1 | \\melody.2 |', '\\repeat volta 2 { \\melody.1 | \\repeat volta 2 { \\melody.2 | } }'),
    emptyScore('piano', 'Piano').replace('\\upper.1 |', '\\repeat volta 2 { \\upper.1 | }'),
  ]) {
    const context = { source, ...await parse(source) }
    assert.equal(canSetClefs(context), false)
    assert.equal(clefMap(context).size, 0)
    assert.ok((await listEvents(source)).every(e => e.canSetClef === false))
    await assert.rejects(edit(source, 0, 'bass', { stream: context.model.streams[0] }), { code: 'unsupported_edit' })
  }
  const source = base.replace('\\melody.2 |', '\\repeat volta 2 { \\melody.2 | }')
  const context = { source, ...await parse(source) }
  assert.equal(canSetClefs({ ...context, locations: new Map() }), false)
  assert.equal(canSetClefs({ ...context, source: source.replace('volta 2', 'volta 3') }), false)
  assert.equal(canSetClefs({ ...context, source: source.replace('\\melody.2 |', '\\melody.3 |') }), false)
})
