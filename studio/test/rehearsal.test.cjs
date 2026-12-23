'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, playback } = require('../engine.cjs')
const { parse, listEvents } = require('../edit.cjs')
const { linearAssemblies } = require('../assembly.cjs')
const { tempoMap, editTempo } = require('../tempo.cjs')
const { rehearsalMap, editRehearsal } = require('../rehearsal.cjs')

const piano = emptyScore('piano', 'Probe 🎼')
  .replace('lower.1 = { R1 }', "lower.1 = { c1 }\nupper.2 = { c'1 }\nlower.2 = { g1 }\nupper.3 = { d'1 }\nlower.3 = { f1 }")
  .replace(/\\(upper|lower)\.1 \|/g, '\\$1.1 | \\$1.2 | \\$1.3 |')
const address = { stream: 'lower', bar: '2', index: 0 }
const mark = (text, source = piano) => source.replace('\\upper.2 |', text + ' \\upper.2 |')
const automatic = { value: '', automatic: true }
const remove = { value: '' }
const snapshot = async source => ({ source, ...await parse(source) })
const apply = (context, fields) => editRehearsal({ ...context, change: { action: 'rehearsal', ...address, ...fields } })
const edit = async (source, fields) => apply(await snapshot(source), fields)

async function signs(source) {
  assert.deepEqual((await check(source)).errors, [])
  const { pages } = await engrave(source)
  const token = /<g data-role="rehearsal_mark" data-a="m:(\d+)\/mark" aria-label="([^"]+)"/g
  return pages.flatMap(page => Array.from(page.svg.matchAll(token), match => [match[1], match[2]]))
}

test('one section label in the first assembly can be edited from another staff without changing playback', async () => {
  const original = piano.replace('lower.2 = { g1 }', 'lower.2 = { << { g1 } \\\\ { a4 b4 <c e>2 } >> }')
  const focus = { ...address, index: 3, head: 1 }
  const before = await playback(original)
  let source = original
  for (const value of ['A', 'B', '12', 'Refrain']) {
    const result = await edit(source, { ...focus, value })
    assert.deepEqual(result.focus, focus)
    source = result.source
    assert.equal(source, mark('\\sectionLabel "' + value + '"', original))
    const context = await snapshot(source)
    const assemblies = linearAssemblies(context)
    assert.deepEqual([...rehearsalMap({ ...context, assemblies })], [
      ['1', { value: '' }], ['2', { value }], ['3', { value: '' }],
    ])
    assert.deepEqual(signsOfTempo(context), [96, 96, 96])
    assert.deepEqual(await signs(source), [['2', value]])
    assert.equal(apply(context, { ...focus, value }).source, source)
  }
  assert.deepEqual(await playback(source), before)
  assert.deepEqual(await edit(source, { ...focus, ...remove }), { source: original, focus })
})

function signsOfTempo(context) {
  return [...tempoMap(context).values()].map(t => t.bpm)
}

test('Ariolos numbers automatic marks only, including after switching between default and fixed labels', async () => {
  const one = (await edit(piano, { ...automatic, bar: '1' })).source
  const ends = (await edit(one, { ...automatic, bar: '3' })).source
  const fixed = (await edit(ends, { value: 'Refrain' })).source
  assert.deepEqual(await signs(fixed), [['1', 'A'], ['2', 'Refrain'], ['3', 'B']])
  const all = (await edit(fixed, automatic)).source
  assert.equal(all, mark('\\mark \\default', ends))
  assert.deepEqual(await signs(all), [['1', 'A'], ['2', 'B'], ['3', 'C']])
  const context = await snapshot(all)
  assert.deepEqual([...rehearsalMap(context).values()], [automatic, automatic, automatic])
  assert.equal(apply(context, automatic).source, all)
  assert.equal(apply(context, { value: 'Refrain' }).source, fixed)
  assert.equal(apply(context, remove).source, ends)
  const shifted = apply(context, { ...remove, bar: '1' })
  assert.deepEqual(await signs(shifted.source), [['2', 'A'], ['3', 'B']])
  assert.deepEqual(await playback(all), await playback(piano))
})

test('insert before the pickup, after the opening tempo, and round-trip both sign forms', async () => {
  const pickup = emptyScore('empty', 'Auftakt')
    .replace('melody.1 =', "melody.0 = { e'4 }\nmelody.1 =")
    .replace('\\melody.1 |', '\\partial 4 \\melody.0 | \\melody.1 |')
  const start = { stream: 'melody', bar: '0' }
  for (const fields of [automatic, { value: 'Intro' }]) {
    const token = fields.automatic ? '\\mark \\default' : '\\sectionLabel "Intro"'
    const { source } = await edit(pickup, { ...start, ...fields })
    assert.equal(source, pickup.replace('\\partial', token + ' \\partial'))
    assert.deepEqual(await signs(source), [['0', fields.value || 'A']])
    assert.equal((await edit(source, { ...start, ...remove })).source, pickup)
    const context = await snapshot(source.replace(' \\tempo 4 = 96', ''))
    const change = { ...address, ...start, action: 'tempo', bpm: 88, unit: '4' }
    const updated = editTempo({ ...context, change })
    assert.ok(updated.source.includes('\\tempo 4 = 88 ' + token + ' \\partial'))
    assert.deepEqual(await signs(updated.source), [['0', fields.value || 'A']])
  }
})

test('comments, quoted commands, line endings and the original separators remain literal', async () => {
  const original = piano
    .replace('\\tempo 4 = 96', '\\tempo "\\\\sectionLabel \\"A\\" 50%" 4 = 96')
    .replace('\\upper.2 |', '% \\mark \\default \\upper.2 | 🎵\n  \\upper.2 |')
    .replaceAll('\n', '\r\n')
  const value = 'Più "forte" 50% \\upper.1 |'
  const added = await edit(original, { value })
  assert.equal(added.source, original.replace('  \\upper.2 |', '  \\sectionLabel ' + JSON.stringify(value) + ' \\upper.2 |'))
  assert.deepEqual(await signs(added.source), [['2', 'Più &quot;forte&quot; 50% \\upper.1 |']])
  assert.equal((await edit(added.source, remove)).source, original)
  const spaced = added.source.replace('  \\sectionLabel ', '  \\sectionLabel \t  ')
  const updated = await edit(spaced, { value: 'B' })
  assert.equal(updated.source, spaced.replace(JSON.stringify(value), '"B"'))
  assert.equal((await edit(updated.source, automatic)).source,
    updated.source.replace('\\sectionLabel \t  "B"', '\\mark \t  \\default'))
  const compact = mark('\\sectionLabel"A"')
  assert.equal((await edit(compact, { value: '12' })).source, mark('\\sectionLabel"12"'))
  const trailing = piano.replace('\\upper.2 |', '\\mark \\default % Keep me\n  \\upper.2 |')
  assert.equal((await edit(trailing, remove)).source, trailing.replace('\\mark \\default ', ''))
})

test('letters in a volta and both endings follow printed order, including after a change to a fixed section label', async () => {
  const source = piano.replace(/\\(upper|lower)\.1 \| \\\1\.2 \| \\\1\.3 \|/g,
    '\\repeat volta 2 { \\$1.1 | } \\alternative { { \\$1.2 | } { \\$1.3 | } }')
    .replace('\\upper.3 |', '% 🎵 \\sectionLabel "Outro" } { \\upper.3 |\n    \\upper.3 |')
  const start = (await edit(source, { ...automatic, bar: '1' })).source
  const first = (await edit(start, automatic)).source
  const second = (await edit(first, { ...automatic, bar: '3' })).source
  assert.ok(second.includes('\\repeat volta 2 { \\mark \\default \\upper.1 | } \\alternative { { \\mark \\default \\upper.2 |'))
  assert.equal(second, first.replace('    \\upper.3 |', '    \\mark \\default \\upper.3 |'))
  assert.deepEqual(await signs(second), [['1', 'A'], ['2', 'B'], ['3', 'C']])
  const result = await edit(second, { value: 'Refrain' })
  assert.deepEqual(result.focus, { ...address, head: 0 })
  assert.equal(result.source, second.replace('\\mark \\default \\upper.2', '\\sectionLabel "Refrain" \\upper.2'))
  assert.deepEqual(await signs(result.source), [['1', 'A'], ['2', 'Refrain'], ['3', 'B']])
  const context = await snapshot(result.source)
  assert.deepEqual([...rehearsalMap(context).values()], [automatic, { value: 'Refrain' }, automatic])
  const lower = (await listEvents(result.source)).filter(e => e.stream === 'lower')
  assert.deepEqual(lower.map(e => e.rehearsal), [automatic, { value: 'Refrain' }, automatic])
  assert.deepEqual(await playback(result.source), await playback(source))
  let restored = result.source
  for (const bar of ['1', '2', '3']) restored = (await edit(restored, { bar, ...remove })).source
  assert.equal(restored, source)
})

test('reject duplicate signs, foreign structures and unsafe positions without guessing an anchor', async () => {
  for (const source of [
    mark('\\mark "A"'), mark('\\mark \\default \\mark \\default'),
    mark('\\sectionLabel "A" \\sectionLabel "B"'), mark('\\sectionLabel "A" \\mark \\default'),
    piano.replace('\\lower.2 |', '\\sectionLabel "Text" \\lower.2 |'),
    piano.replace("c'1", "c'2 \\sectionLabel \"B\" c'2"),
    piano.replace("c'1", "c'2 \\mark \\default c'2"),
    piano.replace('\\lower.2 |', '\\repeat volta 2 { \\lower.2 | }'),
  ]) {
    const context = await snapshot(source)
    assert.equal(rehearsalMap(context).size, 0)
    assert.throws(() => apply(context, automatic), { code: 'unsupported_edit' })
  }
  const context = await snapshot(mark('\\sectionLabel "A"'))
  const assemblies = linearAssemblies(context)
  assert.equal(rehearsalMap({ ...context, locations: new Map() }).size, 0)
  for (const source of [mark('\\sectionLabel "B"'), context.source.replace('\\upper.2 |', '\\upper.1 |')])
    assert.throws(() => apply({ ...context, source, assemblies }, remove), { code: 'unsupported_edit' })
})

test('labels are short, well-formed single lines and automatic marks take no explicit label', async () => {
  const context = await snapshot(piano)
  for (const value of [undefined, null, 12, ' ', '\u200d', 'A\tB', 'A\nB', 'A\u2028B', '\u202e', '\ud800',
    'B'.repeat(41), '🎵'.repeat(41)]) {
    assert.throws(() => apply(context, { value }), { code: 'invalid_edit' })
  }
  for (const fields of [remove, { value: 'A', automatic: true }, { value: '', automatic: 'true' },
    { value: 'A', index: 1 }, { value: 'B', head: 1 }, { value: 'X', bar: '99' }])
    assert.throws(() => apply(context, fields), { code: 'invalid_edit' })
  const limit = 'Ä'.repeat(40)
  assert.deepEqual(await signs(apply(context, { value: limit }).source), [['2', limit]])
})
