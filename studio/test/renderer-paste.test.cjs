'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { openEditor } = require('./renderer-fixture.cjs')

function melody(bars) {
  const cells = bars.map((music, i) => 'melody.' + (i + 1) + ' = { ' + music + ' } % 🎵 ' + (i + 1))
  const refs = bars.map((_, i) => '\\melody.' + (i + 1) + ' |')
  return emptyScore('empty', 'Paste').replace('melody.1 = { R1 }', cells.join('\n'))
    .replace('\\melody.1 |', refs.join(' '))
}

test('Paste · preview and cancel both kinds of overwrite, retain a shortened note, copy and move', async t => {
  const phrase = "c'8( d'8 e'8)"
  const bars = [phrase + ' r8 r2', "g'4 a'4 b'2", "f'8 g'8 a'8 b'8 c''2", 'r4. r8 r2', 'r4. r8 r2']
  const source = melody(bars)
  const { $, key, until, read, editor, session, tool } = await openEditor(t, source, 'en')
  const initial = await session.historyState()
  const shortcut = k => key(k, { metaKey: true })

  function excerpts(bar) {
    assert.equal($('#rebarBefore img').alt, 'Before · Bar ' + bar)
    assert.equal($('#rebarAfter img').alt, 'After · Bar ' + bar)
    assert.equal($('#rebarApply').disabled, false)
    assert.equal($('.previewKeys'), null)
  }
  async function preview(bar) {
    assert.ok(editor.jump(bar))
    await shortcut('v')
    await until(() => $('#modal.rebarPreview[open] #rebarApply'), 'Paste preview in bar ' + bar)
    excerpts(bar)
    assert.equal(await read(), melody(bars))
  }
  async function cancel(bar) {
    $('#rebarCancel').click()
    assert.equal($('#modal').open, false)
    assert.equal(editor.editPoint().bar, bar)
    assert.equal(tool('paste').hidden, false)
    assert.equal(await read(), source)
    assert.deepEqual(await session.historyState(), initial)
  }
  async function selected(bar) {
    await until(() => $('#editStrip').getAttribute('aria-busy') === 'false' &&
      !$('#phraseTools').hidden && editor.editPoint()?.bar === bar && editor.editPoint().index === 2,
      'Select just the pasted eighths in bar ' + bar)
    assert.equal($('#phraseName').textContent, 'Bar ' + bar + ' · 3 positions')
    assert.equal($('#modal').open, false)
    assert.equal(await read(), melody(bars))
  }

  await key('ArrowRight', { shiftKey: true })
  await key('ArrowRight', { shiftKey: true })
  await shortcut('c')
  assert.equal(tool('paste').hidden, false)

  // The third eighth ends halfway through the second quarter. The first
  // preview must explicitly distinguish this from replacing whole notes.
  await preview('2')
  assert.match($('.passageWarning').textContent, /remaining duration of the last note/)
  assert.equal($('#rebarApply').textContent, 'Replace music')
  await cancel('2')
  await preview('3')
  assert.equal($('.passageWarning').textContent, 'Replaces music at destination')
  assert.equal($('#rebarApply').textContent, 'Replace music')
  await cancel('3')

  await preview('2')
  $('#rebarBack').click()
  assert.equal($('#setting-placement').value, 'place')
  assert.equal($('#setting-targetBar').value, '2')
  $('#passagePreview').click()
  await until(() => $('#rebarApply'), 'Reopen the preview after Back')
  assert.match($('.passageWarning').textContent, /remaining duration of the last note/)
  assert.equal(await read(), source)
  $('#rebarApply').click()
  bars[1] = phrase + " a'8 b'2"
  await selected('2')

  // The copy stays available. A free rest takes it immediately.
  assert.equal(tool('paste').hidden, false)
  assert.ok(editor.jump('4'))
  await shortcut('v')
  bars[3] = phrase + ' r8 r2'
  await selected('4')

  // Cutting reserves the selection until the move is explicitly confirmed.
  const beforeMoveSource = await read()
  const beforeMove = await session.historyState()
  await shortcut('x')
  assert.ok(tool('paste').classList.contains('pendingMove'))
  await preview('5')
  assert.equal($('.passageWarning'), null)
  assert.equal($('#rebarApply').textContent, 'Apply')
  assert.equal($('.rebarNav').hidden, false)
  $('#rebarNext').click()
  excerpts('4')
  assert.deepEqual(await session.historyState(), beforeMove)
  $('#rebarApply').click()
  bars[4] = bars[3]
  bars[3] = 'r8 r8 r8 r8 r2'
  await selected('5')
  assert.equal(tool('paste').hidden, true)
  const moved = await session.historyState()
  assert.equal(moved.previous, beforeMove.current)
  await session.restore(moved.previous, moved.hash)
  await until(() => editor.editPoint()?.bar && $('.noteRing'), 'Undo the move')
  assert.equal(await read(), beforeMoveSource)
})
