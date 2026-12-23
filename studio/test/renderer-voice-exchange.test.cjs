'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { openEditor } = require('./renderer-fixture.cjs')

test('a cut can become a voice exchange and both excerpts track the changed notes and rests', async t => {
  const high = "d'4 e'4 f'4 g'4", low = 'a2 r2'
  const source = emptyScore('piano', 'Counterpoint')
    .replace('upper.1 = { R1 }\nlower.1 = { R1 }', [
      "upper.1 = { << { \\grace { g''16 } c''1 } \\\\ { " + high + " } >> }",
      'lower.1 = { g1 }',
      "upper.2 = { e'1 }",
      'lower.2 = { << { g,1 } \\\\ { ' + low + ' } >> }',
    ].join('\n')).replace(/\\(upper|lower)\.1 \|/g, (_, s) => '\\' + s + '.1 | \\' + s + '.2 |')
  const { $, window, key, read, editor, until, tool, session } = await openEditor(t, source, 'en')
  function choose(id, value) {
    const menu = $('#' + id)
    menu.value = value
    assert.equal(menu.value, value)
    menu.dispatchEvent(new window.Event('change', { bubbles: true }))
  }
  const rings = side => [...window.document.querySelectorAll('#rebar' + side + ' .previewVoice')]
    .map(e => e.dataset.anchor).sort()
  await key('a', { ctrlKey: true })
  await key('Enter')
  choose('setting-barTo', '0')
  choose('setting-rowTo', '0')
  $('#measureSubmit').click()
  await key('x', { ctrlKey: true })
  await key('ArrowRight')
  await key('Enter')
  choose('setting-rowFrom', '1')
  choose('setting-rowTo', '1')
  $('#measureSubmit').click()
  await key('v', { ctrlKey: true, shiftKey: true })
  assert.equal($('#voiceMapOperation').value, 'move')
  $('#voiceMapFrom1').click()
  choose('voiceMapOperation', 'exchange')
  $('#voiceMapReview').click()
  await until(() => $('#rebarApply')?.textContent === 'Exchange', 'Exchange the second voices')
  assert.equal($('#rebarAfter img').alt, 'After · Bar 2')
  assert.deepEqual(rings('Before'), ['n:lower.2:1/h0', 'n:lower.2:2'])
  assert.deepEqual(rings('After'), [1, 2, 3, 4].map(n => 'n:lower.2:' + n + '/h0'))
  $('#rebarVoices').click()
  $('#rebarNext').click()
  assert.equal($('#rebarAfter img').alt, 'After · Bar 1')
  assert.ok($('.rebarPair.hideVoices'))
  assert.deepEqual(rings('Before'), [2, 3, 4, 5].map(n => 'n:upper.1:' + n + '/h0'))
  assert.deepEqual(rings('After'), ['n:upper.1:2/h0', 'n:upper.1:3'])
  $('#rebarVoices').click()
  $('#rebarPrev').click()
  assert.equal($('.rebarPair.hideVoices'), null)
  assert.deepEqual(rings('Before'), ['n:lower.2:1/h0', 'n:lower.2:2'])
  assert.equal(await read(), source)
  $('#rebarApply').click()
  await until(() => $('#editStrip').getAttribute('aria-busy') === 'false' &&
    editor.editPoint()?.stream === 'lower' && editor.editPoint()?.voice === 2, 'Destination voice')
  assert.equal(await read(), source.replace(high, low).replace('g,1 } \\\\ { ' + low, 'g,1 } \\\\ { ' + high))
  assert.equal($('.measureBand'), null)
  await key('a', { ctrlKey: true })
  assert.equal(tool('barPaste').hidden, true)
  assert.equal(tool('barVoiceMap').hidden, true)
  const saved = await session.historyState()
  await session.restore(saved.previous, saved.hash)
  assert.equal(await read(), source)
})
