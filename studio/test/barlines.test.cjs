'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { parse } = require('../edit.cjs')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, playback } = require('../engine.cjs')
const { linearAssemblies } = require('../assembly.cjs')
const { barlineMap, editBarline } = require('../barlines.cjs')

const piano = emptyScore('piano', 'Probe 🎼')
  .replace('lower.1 = { R1 }', [
    'lower.1 = { c1 }', "upper.2 = { c'1 }", 'lower.2 = { << { g1 } \\\\ { a4 b4 <c e>2 } >> }',
    "upper.3 = { d'1 }", 'lower.3 = { f1 }',
  ].join('\n')).replaceAll(/\\(upper|lower)\.1 \|/g, '\\$1.1 | \\$1.2 | \\$1.3 |')
const selection = { stream: 'lower', bar: '2', index: 3, head: 1 }
const last = { stream: 'upper', bar: '3', index: 0 }
const snapshot = async source => ({ source, ...await parse(source) })
const change = (context, value, focus = selection) =>
  editBarline({ ...context, change: { action: 'barline', ...focus, value } })
const afterTwo = command => piano.replaceAll(/\\(upper|lower)\.2 \|/g, '$& ' + command)

async function strokes(source, bar) {
  assert.deepEqual((await check(source)).errors, [])
  const { pages } = await engrave(source)
  const path = /<path d="([^"]+)" stroke-width="([\d.]+)" data-role="bar_line" data-a="m:(\d+)\/bar"\/>/g
  return pages.flatMap(page => [...page.svg.matchAll(path)])
    .filter(m => m[3] === bar).flatMap(m => Array(m[1].match(/M/g).length).fill(Number(m[2])))
}

test('ordinary, double and final strokes differ on both staves and their connector, never in playback', async () => {
  const context = await snapshot(piano)
  const assemblies = linearAssemblies(context)
  assert.deepEqual([...barlineMap({ ...context, assemblies })], [
    ['1', { value: '' }], ['2', { value: '' }], ['3', { value: '|.' }],
  ])
  const base = await playback(piano)
  const plain = await strokes(piano, '2')
  assert.equal(plain.length, 3)
  assert.ok(plain.every(w => w === plain[0]))
  const double = change(context, '||')
  assert.deepEqual(double, { source: afterTwo('\\bar "||"'), focus: selection })
  const second = await snapshot(double.source)
  assert.equal(barlineMap(second).get('2').value, '||')
  assert.deepEqual(change(second, '||'), double)
  assert.deepEqual(await strokes(double.source, '2'), plain.concat(plain))
  const final = change(second, '|.')
  assert.deepEqual(final, { source: afterTwo('\\bar "|."'), focus: selection })
  const lines = await strokes(final.source, '2')
  assert.equal(lines.length, 6)
  assert.equal(lines.filter(w => w > plain[0]).length, 3)
  assert.deepEqual(await playback(double.source), base)
  assert.deepEqual(await playback(final.source), base)
  assert.deepEqual(change(await snapshot(final.source), ''), { source: piano, focus: selection })
})

test('resetting the last bar leaves both checks intact and accepts a new double or final barline', async () => {
  const plain = change(await snapshot(piano), '', last).source
  assert.equal(plain, piano.replaceAll(' \\bar "|."', ''))
  assert.equal((await strokes(plain, '3')).length, 3)
  const context = await snapshot(plain)
  assert.deepEqual(barlineMap(context).get('3'), { value: '' })
  assert.equal(change(context, '', last).source, plain)
  const double = change(context, '||', last).source
  assert.equal(double, piano.replaceAll('\\bar "|."', '\\bar "||"'))
  assert.equal((await strokes(double, '3')).length, 6)
  assert.equal(change(await snapshot(double), '|.', last).source, piano)
})

test('quoted bar commands, braces in comments, Unicode, neighboring changes and original spacing survive', async () => {
  const spaced = piano
    .replace('\\upper.2 |', '\\upper.2 | % 🎵 \\bar "||" } \\upper.3 |\n  \\sectionLabel "Più \\\"dolce\\\" 50% \\\\bar" \\bar  \t"||"')
    .replace('\\lower.2 |', '\\lower.2 |\n  \\bar"||" % } \\bar "|."\n  ')
    .replaceAll(' | \\bar "|."', ' | % } \\bar "||"\n  \\bar "|." % Last')
    .replaceAll('\n', '\r\n')
  const context = await snapshot(spaced)
  assert.deepEqual([...barlineMap(context).values()], [{ value: '' }, { value: '||' }, { value: '|.' }])
  const updated = change(context, '|.').source
  assert.equal(updated, spaced.replace('\\bar  \t"||"', '\\bar  \t"|."').replace('\\bar"||"', '\\bar"|."'))
  assert.equal(change(await snapshot(updated), '||').source, spaced)
  const end = change(context, '||', last).source
  assert.equal(end, spaced.replaceAll('\\bar "|." % Last', '\\bar "||" % Last'))
  assert.equal(change(context, '', last).source, spaced.replaceAll('\\bar "|." % Last', ' % Last'))
  for (const source of [updated, end]) assert.deepEqual((await check(source)).errors, [])
})

test('the pickup, following changes and drum staves keep separate addresses', async () => {
  const source = emptyScore('empty', 'Auf')
    .replace('melody.1 =', 'melody.0 = { g4 }\nmelody.1 =')
    .replace('\\melody.1 |', '\\partial 4 \\melody.0 | % 🎵\n  \\key g \\major \\tempo 4 = 72 \\melody.1 |')
  const pickup = { stream: 'melody', bar: '0', index: 0 }
  const double = change(await snapshot(source), '||', pickup).source
  assert.equal(double, source.replace('\\melody.0 |', '\\melody.0 | \\bar "||"'))
  assert.equal((await strokes(double, '0')).length, 2)
  assert.equal(change(await snapshot(double), '', pickup).source, source)
  const jazz = emptyScore('jazz', 'Band')
  const first = { stream: 'tenorSax', bar: '1', index: 0 }
  const band = change(await snapshot(jazz), '||', first).source
  assert.equal(band, jazz.replaceAll('\\bar "|."', '\\bar "||"'))
  assert.ok(band.includes('\\drumPart.1 | \\bar "||"'))
  assert.deepEqual((await check(band)).errors, [])
})

test('do not edit repeated, ambiguous, unsupported, stale or unsynchronized boundaries', async () => {
  for (const source of [
    afterTwo('\\bar "||" \\bar "||"'), afterTwo('\\bar ":|."'),
    afterTwo('\\bar "||"').replace('\\lower.2 | \\bar "||"', '\\lower.2 | \\bar "|."'),
    piano.replace('\\upper.2 |', '\\upper.2 | \\bar "||"'),
    piano.replaceAll(/\\(upper|lower)\.2 \|/g, '\\repeat volta 2 { $& }'),
    piano.replace("c'1 }", "c'1 \\bar \"||\" }"),
  ]) {
    const context = await snapshot(source)
    assert.ok(!barlineMap(context).has('2'), source)
    assert.throws(() => change(context, '|.'), { code: 'unsupported_edit' })
  }
  const context = await snapshot(afterTwo('\\bar "||"'))
  const stale = { ...context, source: afterTwo('\\bar "|."') }
  assert.throws(() => change(stale, ''), { code: 'unsupported_edit' })
  assert.equal(barlineMap({ ...context, locations: new Map() }).size, 0)
})

test('reject unrecognized forms, repeat glyphs and invalid addresses', async () => {
  const context = await snapshot(piano)
  for (const value of ['|', '.|', '|:', ':|.', '||:', '!', 'none', '" \\mark \\default', null, [], 1, undefined])
    assert.throws(() => change(context, value), { code: 'invalid_edit' })
  for (const fields of [{ index: 4 }, { head: 2 }, { stream: 'other' }, { bar: '0' }, { remove: true }])
    assert.throws(() => change(context, '||', { ...selection, ...fields }), { code: 'invalid_edit' })
})
