'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { openEditor } = require('./renderer-fixture.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { engrave, inspect } = require('../engine.cjs')
const { makeIndex } = require('../renderer/notation.js')

test('an opening grace, triplet bracket and principal have three different printed anchors at one logical beat', async t => {
  const source = emptyScore('empty', 'Triole').replace('melody.1 = { R1 }',
    "melody.1 = { \\tuplet 3/2 { c'8 d'8 e'8 } f'2. }")
  const { $, tool, key, until, read, editor } = await openEditor(t, source)
  const point = editor.editPoint()
  assert.equal(tool('graces').disabled, false)
  await key('v')
  await until(() => $('#graceApply'), 'Add grace to first triplet note')
  $('#graceApply').click()
  const ready = index => $('#editStrip').getAttribute('aria-busy') === 'false' &&
    $('.noteRing')?.dataset.anchor === 'n:melody.1:' + index + '/h0'
  await until(() => ready(1), 'Principal after opening grace')
  const written = await read()
  assert.equal(written, source.replace("c'8", "\\acciaccatura { d'8 } c'8"))
  assert.deepEqual(editor.editPoint(), point)
  assert.equal(tool('tuplet').disabled, false)
  tool('tuplet').click()
  await until(() => !$('#markTools').hidden, 'Select the original bracket')
  assert.equal(tool('untuplet').hidden, true)
  assert.equal(tool('regroup').hidden, true)
  await key('Escape')
  await until(() => ready(1), 'Return to the principal')
  const { source: moved } = await editScore(written, { action: 'transposeBars', bar: '1', targetKey: 'd' })
  assert.match(moved, /\\acciaccatura \{ e'8 \} d'8 e'8 fs'8/)
  const index = makeIndex({ ...await engrave(moved), summary: await inspect(moved) }, await listEvents(moved))
  assert.equal(index.ordered.length, 4)
  const first = index.ordered[0]
  assert.equal(first.tuplet.count, 3)
  for (const [role, suffix] of [['grace', '0/h0'], ['tuplet', '0/tuplet']]) {
    const mark = index.marks[0].find(m => m.role === role)
    assert.equal(mark.event, first)
    assert.equal(mark.anchor.a, 'n:melody.1:' + suffix)
  }
  assert.equal(first.heads[0].a, 'n:melody.1:1/h0')
  await key('v')
  await until(() => $('#graceRemove'), 'Remove grace')
  $('#graceRemove').click()
  await until(() => ready(0), 'Principal after removal')
  assert.equal(await read(), source)
  assert.deepEqual(editor.editPoint(), point)
})
