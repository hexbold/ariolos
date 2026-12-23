'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { previewEdit } = require('../session.cjs')
const { listEvents } = require('../edit.cjs')

const part = (...lines) => emptyScore('empty', 'Ab Einsatz zwei 🎵')
  .replace('melody.1 = { R1 }', lines.map((music, i) =>
    'melody.' + (i + 1) + ' = { << { g1 } \\\\ { ' + music + ' } >> }').join('\n'))
  .replace('\\melody.1 |', lines.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' ')).replaceAll('\n', '\r\n')
const at = (index, bar = '1') => ({ bar, index })
const span = (source, operation, other) => previewEdit(source, {
  action: 'range', stream: 'melody', operation, ...at(2), end: at(3), ...other,
})

for (const [operation, property] of [
  ['slur', 'slurEnd'], ['phraseSlur', 'phraseSlurEnd'], ['crescendo', 'hairpinEnd'],
  ['decrescendo', 'hairpinEnd'], ['trillSpan', 'trillSpanEnd'], ['pedal', 'pedalEnd'],
]) test(operation + ' · start after a spacer in voice two, extend across the bar, move start, remove', async () => {
  const source = part("s4 c'4 d'4 e'4", "f'4 g'4 s2")
  const added = await span(source, operation)
  const moved = await span(added.source, operation, { moveEnd: at(2, '2') })
  const end = at(2, '2')
  const shifted = await span(moved.source, operation, { end, moveStart: at(3) })
  assert.equal(shifted.focus.index, 3)
  assert.deepEqual((await listEvents(shifted.source)).find(e => e.bar === '1' && e.index === 3)[property], end)
  assert.equal((await span(shifted.source, operation, { ...at(3), end })).source, source)
})

test('never jump an invisible beat, including when moving either endpoint', async () => {
  const source = part("b8 c'8( d'8) s8 e'8( f'8) g'4")
  for (const fields of [{ moveEnd: at(5) }, { ...at(5), end: at(6), moveStart: at(3) },
    { end: at(6) }, { ...at(1), end: at(7) }]) {
    await assert.rejects(span(source, 'slur', fields), {
      code: 'unsupported_edit', message: 'Select a continuous passage of simple notes and rests.',
    })
  }
  await assert.rejects(span(source, 'slur', { moveEnd: at(4) }), { code: 'invalid_edit' })
})

test('a later mark cannot hide an earlier open span across an invisible beat', async () => {
  const source = part("b8( s8 c'4 d'4 e'4)")
  await assert.rejects(span(source, 'slur', { ...at(3), end: at(4) }),
    { code: 'unsupported_edit', message: 'This span would overlap another marking.' })
})
