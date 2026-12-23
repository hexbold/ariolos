'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { openEditor } = require('./renderer-fixture.cjs')

test('measure dialog · adjust the selection, check the following key, go back, apply once and undo', async t => {
  const bars = [1, 2, 3, 4]
  const source = emptyScore('piano', 'Modulation')
    .replace('upper.1 = { R1 }\nlower.1 = { R1 }', bars.map(n =>
      'upper.' + n + " = { c'2^\\markup { \\bold \"Cmaj7/E\" } d'2 }\nlower." + n + ' = { g1 }').join('\n'))
    .replace(/\\(upper|lower)\.1 \|/g, (_, s) => bars.map(n => '\\' + s + '.' + n + ' |').join(' '))
  const { $, window, until, key, read, session, editor, tool } = await openEditor(t, source, 'en')
  function choose(name, value) {
    const menu = $('#setting-' + name)
    menu.value = value
    assert.equal(menu.value, value)
    menu.dispatchEvent(new window.Event('change', { bubbles: true }))
  }
  await key('a', { metaKey: true })
  await until(() => !tool('barTranspose').hidden && $('.measureBand'), 'All staves selected')
  await key('Enter')
  $('#selectAllMeasures').click()
  choose('barFrom', '1')
  choose('barTo', '2')
  $('#measureSubmit').click()
  await key('Enter', { shiftKey: true })
  assert.equal($('#setting-transposeBy').value, 'tonic')
  assert.equal($('#setting-direction').value, 'closest')
  assert.equal($('#passagePreview').disabled, true)
  assert.ok($('#transposeHarmony').checked)
  $('#transposeHarmony').click()
  choose('targetKey', 'd/major')
  $('#passagePreview').click()
  await until(() => $('.previewKeys'), 'First comparison')
  assert.match($('.previewKeys').textContent, /Bar 2.*C major → D major/)
  $('#rebarNext').click()
  $('#rebarNext').click()
  assert.match($('.previewKeys').textContent, /Bar 4.*C major.*after selection/)
  assert.equal($('#rebarNext').disabled, true)
  assert.equal(await read(), source)
  $('#rebarBack').click()
  assert.equal($('#setting-targetKey').value, 'd/major')
  assert.equal($('#transposeHarmony').checked, false)
  choose('transposeBy', 'fixed')
  choose('direction', 'down')
  choose('interval', '2')
  choose('quality', '3')
  $('#transposeHarmony').click()
  $('#passagePreview').click()
  await until(() => $('.previewKeys'), 'Minor third down')
  assert.match($('.previewKeys').textContent, /C major → A major/)
  $('#rebarApply').click()
  await until(() => $('#editStrip').getAttribute('aria-busy') === 'false' &&
    editor.editPoint()?.bar === '2' && $('.measureBand[data-bar="3"]'), 'Selection restored')
  assert.equal(window.document.querySelectorAll('.measureBand').length, 4)
  const result = await read()
  for (const n of bars) {
    const expected = n === 2 || n === 3 ? 'Amaj7/C#' : 'Cmaj7/E'
    assert.ok(result.includes('upper.' + n + " = { " + (n === 2 || n === 3 ? 'a' : "c'") +
      '2^\\markup { \\bold "' + expected + '" }'))
  }
  const state = await session.historyState()
  assert.ok(state.previous)
  await session.restore(state.previous, state.hash)
  await until(() => editor.editPoint()?.bar && $('.noteRing'), 'Selection restored after undo')
  assert.equal(await read(), source)
})
