'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { openEditor } = require('./renderer-fixture.cjs')

test('select a printed slur after a hidden beat, move its end and delete only the slur', async t => {
  const source = emptyScore('empty', 'Einsatz').replace('R1', "<< { s4 c'4( d'4) e'4 } \\\\ { g1 } >>")
  const { $, key, read, editor, until } = await openEditor(t, source)
  assert.equal(editor.editPoint().index, 1)
  await key('F10', { shiftKey: true })
  const slur = $('.selectionMenu [data-kind=slur]')
  assert.ok(slur && !slur.disabled)
  slur.click()
  await until(() => !$('#markTools').hidden, 'Bogen ausgewählt')
  const saved = () => $('#editStrip').getAttribute('aria-busy') === 'false'
  await key('ArrowRight')
  const longer = source.replace("d'4) e'4", "d'4 e'4)")
  await until(async () => saved() && await read() === longer, 'Bogenende verlängern')
  assert.equal($('#markTools').hidden, false)
  await key('Backspace')
  await until(() => saved() && $('#markTools').hidden, 'Nur den Bogen entfernen')
  assert.equal(await read(), source.replace("c'4( d'4)", "c'4 d'4"))
  assert.equal(editor.editPoint().index, 1)
})
