'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const engine = require('../engine.cjs')
const { starter, templates } = require('../operations.cjs')
const { appendBar } = require('../append-bar.cjs')

for (const template of templates) {
  test('append updates every definition and reference in ' + template, async () => {
    const before = await starter('Étude 🎶', template)
    const original = await engine.inspect(before)
    const stream = original.streams.at(-1)
    const bar = String(original.bars + 1)
    const { source, focus } = await appendBar(before, { action: 'append', stream })
    assert.deepEqual(focus, { stream, bar, index: 0, head: 0 })
    const definitions = original.streams.map(name => {
      const drums = before.includes(name + '.1 = \\drummode')
      return name + '.' + bar + ' = ' + (drums ? '\\drummode ' : '') + '{ R1 }'
    })
    let restored = source.replace('\n' + definitions.join('\n') + '\n', '')
    for (const name of original.streams) restored = restored.replace(' \\' + name + '.' + bar + ' |', '')
    assert.equal(restored, before)
    const layout = await engine.engrave(source)
    assert.deepEqual(layout.pages.flatMap(page => page.measures.map(m => String(m.n))),
      [...original.barLabels, bar])
    assert.ok(layout.pages.some(page => page.anchors.some(anchor =>
      anchor.role === 'rest' && anchor.a === 'n:' + stream + '.' + bar + ':0')))
    assert.equal((await engine.playback(source)).bar_map.bars.length, original.bars + 1)
  })
}

test('append follows the last meter, preserves comments and accepts a distinct assembly name', async () => {
  const before = (await starter('Lied 🎵', 'empty'))
    .replace('melody.1 = { R1 }', 'melody.1 = { R1 }\nmelody.2 = { R2. } % hüten')
    .replace('melody = {', '% \\melody.2 | leave this alone\nsong = {')
    .replace('\\melody.1 |', '\\melody.1 | \\time 3/4 \\melody.2 | % \\melody.2 |\n ')
    .replace('} \\melody\n', '} \\song\n')
    .replaceAll('\n', '\r\n')
  await engine.inspect(before)
  const { source, focus } = await appendBar(before, { action: 'append' })
  assert.deepEqual(focus, { stream: 'melody', bar: '3', index: 0, head: 0 })
  assert.ok(source.includes('melody.2 = { R2. } % hüten\r\n\r\nmelody.3 = { R2. }\r\n'))
  assert.ok(source.includes('% \\melody.2 | leave this alone\r\nsong = {'))
  assert.ok(source.includes('\\melody.2 | % \\melody.2 |\r\n  \\melody.3 |\r\n'))
  assert.deepEqual((await engine.inspect(source)).barLabels, ['1', '2', '3'])
})

test('a pickup gets a full following bar, including compound or irregular meters', async () => {
  const pickup = (await starter('Study'))
    .replace('melody.1 = { R1 }', 'melody.0 = { r4 }')
    .replace('\\melody.1 |', '\\partial 4 \\melody.0 |')
  for (const [meter, rest] of [['6/8', 'R2.'], ['5/4', 'R1*5/4'], ['2,2,3 7/8', 'R2..'], ['2/1', 'R\\breve']]) {
    const { source, focus } = await appendBar(pickup.replace('4/4', meter), { action: 'append' })
    assert.equal(focus.bar, '1')
    assert.ok(source.includes('melody.1 = { ' + rest + ' }'))
    assert.deepEqual((await engine.inspect(source)).barLabels, ['0', '1'])
  }
})

test('append follows the closing repeat, refuses terminal marks and an unknown target', async () => {
  const original = await starter('Rondo')
  const repeat = original.replace('\\melody.1 |', '\\repeat volta 2 { \\melody.1 | }')
  const { source } = await appendBar(repeat, { action: 'append' })
  assert.ok(source.includes('\\repeat volta 2 { \\melody.1 | } \\melody.2 | \\bar "|."'))
  assert.deepEqual((await engine.playback(source)).bar_map.bars.map(b => b.n), [1, 1, 2])
  const fine = original.replace('\\melody.1 |', '\\melody.1 | \\fine')
  await engine.inspect(fine)
  await assert.rejects(appendBar(fine, { action: 'append' }), { code: 'unsupported_edit' })
  await assert.rejects(appendBar(original, { action: 'append', stream: 'lower' }), { code: 'invalid_edit' })
})

test('a closing double barline stays on its existing bar when appending', async () => {
  const original = (await starter('Rondo')).replace('"|."', '"||"')
  const { source } = await appendBar(original, { action: 'append' })
  assert.match(source, /\\melody\.1 \|\s*\\bar "\|\|"\s*\\melody\.2 \|/)
  assert.equal((await engine.inspect(source)).bars, 2)
})

test('append refuses multiple simultaneous streams that need spacers on a shared staff', async () => {
  const shared = (await starter('Duo', 'piano'))
    .replace('\\clef bass', '\\clef treble')
    .replace('R1', "e'1")
    .replace('R1', "c'1")
    .replace('\\new PianoStaff', '\\new Staff')
    .replace('\\new Staff \\upper', '\\new Voice = "upper" \\upper')
    .replace('\\new Staff \\lower', '\\new Voice = "lower" \\lower')
  await engine.inspect(shared)
  await assert.rejects(appendBar(shared, { action: 'append' }), { code: 'unsupported_edit' })
})
