'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { openEditor } = require('./renderer-fixture.cjs')

test('a hairpin belongs to the lower principal note even when grace and tuplet marks share its beat', async t => {
  const upper = "\\grace { b'16 } c''2 d''2"
  const lower = "\\tuplet 3/2 { \\acciaccatura { b16 } c'8\\< d'8 e'8\\! } \\tempo 4=92 f'2."
  const source = emptyScore('empty', 'Verzierungen').replace('R1', '<< { ' + upper + ' } \\\\ { ' + lower + ' } >>')
  const { $, key, read, editor, until, tool } = await openEditor(t, source, 'en')
  await key('2', { altKey: true, code: 'Digit2' })
  await until(() => editor.editPoint()?.voice === 2, 'Lower voice')
  const point = editor.editPoint()
  assert.equal(point.index, 2)
  assert.equal($('.noteRing').dataset.anchor, 'n:melody.1:4/h0')
  await key('F10', { shiftKey: true })
  const hairpin = $('.selectionMenu [data-kind=hairpin]')
  assert.ok(hairpin && !hairpin.disabled)
  hairpin.click()
  await until(() => !$('#markTools').hidden, 'Selected the crescendo')
  const ready = () => $('#editStrip').getAttribute('aria-busy') === 'false'
  const check = async expected => {
    await until(async () => ready() && await read() === expected, 'Edit the hairpin alone')
    assert.deepEqual(editor.editPoint(), point)
  }
  await key('ArrowRight')
  const longer = source.replace("e'8\\!", "e'8").replace("f'2.", "f'2.\\!")
  await check(longer)
  assert.equal(tool('reverse').hidden, false)
  tool('reverse').click()
  await check(longer.replace('\\<', '\\>'))
  await key('Delete')
  await check(source.replace('\\<', '').replace('\\!', ''))
  assert.equal($('#markTools').hidden, true)
  assert.equal($('.noteRing').dataset.anchor, 'n:melody.1:4/h0')
})
