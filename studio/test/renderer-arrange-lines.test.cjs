'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { openEditor } = require('./renderer-fixture.cjs')

test('a selected bar that cuts a slur is recoverable by extending the range before distributing', async t => {
  const source = emptyScore('piano', 'Legato')
    .replace('upper.1 = { R1 }\nlower.1 = { R1 }', [
      "upper.1 = { <c' e'>1( }", 'lower.1 = { R1 }',
      "upper.2 = { <d' f'>1) }", 'lower.2 = { R1 }',
    ].join('\n')).replace(/\\(upper|lower)\.1 \|/g, (_, s) => '\\' + s + '.1 | \\' + s + '.2 |')
  const { $, key, read, until, window } = await openEditor(t, source, 'en')
  await key('ArrowDown', { shiftKey: true })
  await key('a')
  assert.equal($('#arrangeReview').disabled, false)
  $('#arrangeReview').click()
  await until(() => $('#arrangeError')?.textContent, 'Cut slur explained')
  assert.match($('#arrangeError').textContent, /line or tie crosses/)
  assert.equal($('#rebarApply'), null)
  assert.equal(await read(), source)
  $('#arrangeCancel').click()
  await key('ArrowRight', { shiftKey: true })
  await key('a')
  assert.equal($('#arrangeOperation').value, 'explode')
  $('#arrangeReview').click()
  await until(() => $('#rebarApply') || $('#arrangeError')?.textContent, 'Two complete measures')
  assert.ok($('#rebarApply'), $('#arrangeError')?.textContent)
  assert.equal($('#rebarBefore img').alt, 'Before · Bar 1')
  $('#rebarNext').click()
  assert.equal($('#rebarAfter img').alt, 'After · Bar 2')
  $('#rebarApply').click()
  await until(() => $('#editStrip').getAttribute('aria-busy') === 'false' &&
    window.document.querySelectorAll('.measureBand').length === 4, 'Slurs on both staves')
  assert.equal(await read(), source.replace("<c' e'>1(", "e'1(").replace("<d' f'>1)", "f'1)")
    .replace('lower.1 = { R1 }', "lower.1 = { c'1( }").replace('lower.2 = { R1 }', "lower.2 = { d'1) }"))
})
