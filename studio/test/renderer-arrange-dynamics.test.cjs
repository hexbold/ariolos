'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { openEditor } = require('./renderer-fixture.cjs')

test('a different inherited dynamic is explicit before moving a chord tone to the lower staff', async t => {
  const source = emptyScore('piano', 'Dynamik')
    .replace('upper.1 = { R1 }\nlower.1 = { R1 }', [
      "upper.1 = { c'1\\p }", 'lower.1 = { g1\\f }',
      "upper.2 = { <c' e'>1 }", 'lower.2 = { R1 }',
    ].join('\n')).replace(/\\(upper|lower)\.1 \|/g, (_, s) => '\\' + s + '.1 | \\' + s + '.2 |')
  const { $, key, read, until, editor } = await openEditor(t, source)
  assert.ok(editor.jump('2'))
  await key('ArrowDown', { shiftKey: true })
  await key('a')
  $('#arrangeReview').click()
  await until(() => $('#rebarApply'), 'Dynamik in der Vorschau')
  assert.match($('.passageWarning').textContent, /Dynamik der Zielzeile/)
  assert.equal($('#rebarApply').textContent, 'Mit Zieldynamik übernehmen')
  $('#rebarCancel').click()
  assert.equal(await read(), source)
})
