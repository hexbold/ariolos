'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { openEditor } = require('./renderer-fixture.cjs')

const source = emptyScore('piano', 'Pausen')
  .replace('upper.1 = { R1 }\nlower.1 = { R1 }', [
    "upper.1 = { << { c'4 s4 d'2 } \\\\ { e4 s4 g4 s4 } >> } % s4 🎹",
    'lower.1 = { s1 }',
    "upper.2 = { s4 s4 d'2 }",
    'lower.2 = { a4 s4 s2 }',
    "upper.3 = { b'2 s2 }",
    'lower.3 = { s1 } % s1',
  ].join('\n'))
  .replace(/\\(upper|lower)\.1 \|/g, (_, stream) => [1, 2, 3].map(n => '\\' + stream + '.' + n + ' |').join(' '))
  .replaceAll('\n', '\r\n')

test('Shift V · combine search results across voices and staves, preview and restore in one edit', async t => {
  const { $, window, until, key, read, editor, session } = await openEditor(t, source)
  const initial = await session.historyState()
  const check = id => $('#hiddenRests input[value="' + id + '"]')
  const search = text => {
    const filter = $('#restSearch')
    filter.value = text
    filter.dispatchEvent(new window.Event('input', { bubbles: true }))
    const shown = window.document.querySelectorAll('#hiddenRests .restRow:not([hidden]) input')
    return [...shown].map(input => input.value)
  }
  async function preview() {
    $('#restReview').click()
    await until(() => $('#rebarApply') || $('.restBody .errorText')?.textContent, 'Preview hidden rests')
    assert.ok($('#rebarApply'), $('.restBody .errorText')?.textContent)
    assert.equal($('#rebarApply').textContent, 'Einblenden')
    assert.equal($('#rebarApply').disabled, false)
    assert.match($('.rebarInfo strong').textContent, /3 Pausen/)
    assert.equal($('#rebarBefore img').alt, 'Vorher · Takt 1')
    assert.equal($('#rebarAfter img').alt, 'Nachher · Takt 1')
    $('#rebarNext').click()
    assert.equal($('#rebarAfter img').alt, 'Nachher · Takt 3')
    assert.equal($('#rebarNext').disabled, true)
    assert.equal(await read(), source)
    assert.deepEqual(await session.historyState(), initial)
  }

  await key('v', { shiftKey: true })
  await until(() => $('#restSearch'), 'Rest list')
  assert.equal($('#restReview').disabled, true)
  assert.equal($('#hideRest'), null)
  assert.equal(window.document.querySelectorAll('#hiddenRests button[data-rest]').length, 10)
  assert.deepEqual(search('lower Takt 3'), ['n:lower.3:0'])
  const whole = 'n:lower.3:0'
  assert.match(check(whole).labels[0].textContent, /Ganzer Takt/)
  check(whole).labels[0].querySelector('span').click()
  assert.equal($('#restSelectAll').checked, true)
  assert.deepEqual(search('Takt 1 Stimme 2'), ['n:upper.1:4', 'n:upper.1:6'])
  assert.equal($('#restSelectAll').checked, false)
  assert.equal($('#restSelectAll').indeterminate, false)
  check('n:upper.1:4').click()
  assert.equal($('#restSelectAll').indeterminate, true)
  $('#restSelectAll').click()
  assert.equal($('#restSelected').textContent, '3 ausgewählt · 1 außerhalb der Suche')
  $('#restSelectAll').click()
  assert.equal($('#restSelected').textContent, '1 ausgewählt · 1 außerhalb der Suche')
  assert.deepEqual(search('Takt 12'), [])
  assert.equal($('#restSelectAll').disabled, true)
  assert.equal($('#restReview').disabled, false)
  assert.equal(check(whole).checked, true)
  search('Takt 1 Stimme 2')
  $('#restSelectAll').click()
  await preview()
  $('#rebarBack').click()
  assert.equal($('#restSearch').value, 'Takt 1 Stimme 2')
  assert.equal($('#restSelectAll').checked, true)
  assert.equal(check(whole).checked, true)
  assert.equal($('#restSelected').textContent, '3 ausgewählt · 1 außerhalb der Suche')
  await preview()
  $('#rebarApply').click()
  await until(() => $('#editStrip').getAttribute('aria-busy') === 'false' &&
    editor.editPoint()?.index === 4 && editor.editPoint().voice === 2, 'First restored rest selected')
  const restored = source.replace('e4 s4 g4 s4', 'e4 r4 g4 r4').replace('lower.3 = { s1 }', 'lower.3 = { R1 }')
  assert.equal(await read(), restored)
  const saved = await session.historyState()
  await session.restore(saved.previous, saved.hash)
  await until(() => editor.editPoint()?.bar && $('.noteRing'), 'Undo all three rests')
  assert.equal(await read(), source)

  // Clearing and then marking a different rest does not change the direct
  // Show button. It still restores just its own row, without a preview.
  require('../renderer/ui.js').localize(true)
  await key('v', { shiftKey: true })
  await until(() => $('#restSearch'), 'Rest list in English')
  assert.deepEqual(search('Bar 1 Voice 2'), ['n:upper.1:4', 'n:upper.1:6'])
  $('#restSelectAll').click()
  assert.equal($('#restSelected').textContent, '2 selected')
  $('#restClear').click()
  assert.equal($('#restReview').disabled, true)
  assert.equal(check('n:upper.1:4').checked, false)
  check('n:upper.1:6').click()
  search('lower Bar 3')
  const direct = $('#hiddenRests button[data-rest="' + whole + '"]')
  assert.equal(direct.querySelector('b').textContent, 'Show')
  direct.click()
  await until(() => $('#editStrip').getAttribute('aria-busy') === 'false' &&
    editor.editPoint()?.stream === 'lower' && editor.editPoint().bar === '3', 'Show one rest')
  assert.equal($('#modal').open, false)
  assert.equal(await read(), source.replace('lower.3 = { s1 }', 'lower.3 = { R1 }'))
  await key('v', { shiftKey: true })
  await until(() => $('#hideRest'), 'Hide the selected plain rest')
  $('#hideRest').click()
  await until(async () => $('#editStrip').getAttribute('aria-busy') === 'false' &&
    (await read()) === source, 'Hide the same rest')

  await t.test('Never truncate a bulk selection or offer to hide a locked rest', () => {
    const { restList } = require('../renderer/rest-list.js')
    const { dismiss } = require('../renderer/ui.js')
    const hidden = Array.from({ length: 513 }, (_, i) => ({
      stream: i === 512 ? 'lower' : 'upper', bar: String(i + 1), index: 0, voice: 1, duration: '1', fullRest: true,
    }))
    let chosen
    const point = { freeRest: true, visibilityLocked: true, line: 1, col: 1, stream: 'upper', bar: '1', index: 0,
      pitches: [], engraved: 'n:upper.1:0', heads: [{ role: 'rest', a: 'n:upper.1:0', line: 1, col: 1 }] }
    restList({ hidden, summary: { parts: [] }, point, review: rests => { chosen = rests } })
    assert.equal($('#hideRest'), null)
    assert.equal($('#restSelectAll').disabled, true)
    assert.deepEqual(search('Bar 2'), ['n:upper.2:0'])
    assert.equal(search('upper').length, 512)
    $('#restSelectAll').click()
    assert.equal(check('n:lower.513:0').disabled, true)
    assert.equal($('#restSelected').textContent, '512 selected')
    $('#restSearch').dispatchEvent(new window.KeyboardEvent('keydown', { bubbles: true, key: 'Enter', metaKey: true }))
    assert.deepEqual(chosen, hidden.slice(0, 512))
    dismiss()
  })
})
