'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { openEditor } = require('./renderer-fixture.cjs')

test('a short triplet reports its actual playback limit to both the insert button and the keyboard', async t => {
  const source = emptyScore('empty', 'Presto').replace('melody.1 = { R1 }',
    'melody.1 = { \\tuplet 3/2 { c128 d128 e128 } r64 r32 r16 r8 r4 r2 }')
  const { $, key, read, until, window } = await openEditor(t, source, 'en')
  await key('v')
  await until(() => $('#graceAdd'), 'Open grace input')
  const insert = $('#graceAdd')
  assert.match($('.graceHint').textContent, /10 grace notes/)
  for (let i = 1; i < 10; i++) {
    assert.equal(insert.disabled, false)
    insert.click()
  }
  assert.ok(insert.disabled)
  const sequence = $('.graceSequence')
  assert.equal(sequence.children.length, 10)
  const another = () => window.document.activeElement.dispatchEvent(new window.KeyboardEvent('keydown',
    { key: 'f', code: 'KeyF', shiftKey: true, bubbles: true, cancelable: true }))
  another()
  assert.equal(sequence.children.length, 10)
  $('#graceDelete').click()
  assert.equal(insert.disabled, false)
  another()
  assert.equal(sequence.children.length, 10)
  assert.ok(insert.disabled)
  $('#graceCancel').click()
  assert.equal(await read(), source)
})
