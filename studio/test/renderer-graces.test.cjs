'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { openEditor } = require('./renderer-fixture.cjs')

test('Vorschläge · Konflikt in Stimme 2 im Dialog korrigieren und die Gruppe wieder entfernen', async t => {
  const source = emptyScore('empty', 'Zwei Stimmen 🎵').replace('R1', "<< { d'1 } \\\\ { c'1 } >>")
  const added = source.replace("{ c'1 }", "{ \\acciaccatura { e'8 } c'1 }")
  const { $, tool, key, until, read, editor, window } = await openEditor(t, source)
  const errors = []
  window.addEventListener('error', e => errors.push(e.error ?? e.message))
  window.addEventListener('unhandledrejection', e => errors.push(e.reason))
  const selected = { stream: 'melody', bar: '1', index: 1, head: 0, beat: 0, voice: 2 }
  const form = () => $('#modal.graceDialog .graceForm')
  const current = () => $('.graceForm [data-grace-index="0"][aria-pressed=true] strong')
  async function saved(text, active, engraved) {
    await until(() => !form() && $('#editStrip').getAttribute('aria-busy') === 'false' &&
      tool('graces').getAttribute('aria-pressed') === String(active), 'Bearbeitung in Stimme 2 abschließen')
    assert.equal(await read(), text)
    assert.deepEqual(editor.editPoint(), selected)
    assert.equal($('#editFeedback').hidden, true)
    assert.equal($('.noteRing').dataset.anchor, 'n:melody.1:' + engraved + '/h0')
  }

  assert.equal(editor.editPoint().voice, 1)
  await key('2', { altKey: true, code: 'Digit2' })
  await until(() => editor.editPoint()?.voice === 2, 'Zweite Stimme auswählen')
  assert.deepEqual(editor.editPoint(), selected)
  assert.ok(!tool('graces').disabled)
  await key('v')
  await until(current, 'Vorschlagsdialog öffnen')
  const dialog = form()
  assert.match($('#modalTitle').textContent, /Stimme 2/)
  assert.equal(current().textContent, 'D4')
  assert.equal($('.graceTarget strong').textContent, 'C4')
  assert.equal($('#graceApply').textContent, 'Übernehmen')
  const error = $('.graceForm [role=alert]')
  $('#graceApply').click()
  await until(() => !error.hidden && !dialog.inert, 'Gleichzeitiges D der ersten Stimme erkennen')
  assert.equal(form(), dialog)
  assert.match(error.textContent, /denselben Ton einer anderen Stimme/)
  assert.equal(await read(), source)
  assert.deepEqual(editor.editPoint(), selected)

  const focused = window.document.activeElement
  assert.ok(focused.matches('.graceForm button'))
  const letter = new window.KeyboardEvent('keydown', { key: 'e', code: 'KeyE', bubbles: true, cancelable: true })
  focused.dispatchEvent(letter)
  assert.ok(letter.defaultPrevented)
  assert.equal(current().textContent, 'E4')
  assert.ok(error.hidden)
  assert.equal(await read(), source)
  $('#graceApply').click()
  await saved(added, true, 2)

  await key('v')
  await until(() => $('#graceRemove'), 'Vorhandene Vorschlagsgruppe öffnen')
  assert.equal(current().textContent, 'E4')
  assert.match($('#modalTitle').textContent, /Stimme 2/)
  $('#graceRemove').click()
  await saved(source, false, 1)
  await new Promise(resolve => window.requestAnimationFrame(() => window.requestAnimationFrame(resolve)))
  assert.deepEqual(errors, [])
})
