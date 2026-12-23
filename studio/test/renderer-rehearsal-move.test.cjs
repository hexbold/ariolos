'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { engrave, inspect } = require('../engine.cjs')
const { listEvents } = require('../edit.cjs')
const { openEditor } = require('./renderer-fixture.cjs')

test('drag a rehearsal letter across its neighbour, exchange with a label, and move by bar with keys', async t => {
  const music = ['R1', "c'4 d'4 e'4 f'4", 'R1', "d'2 c'2", 'R1']
  const first = '\\mark \\default ', text = '\\sectionLabel "Trio" '
  function score(labels) {
    return emptyScore('piano', 'Probenzeichen')
      .replace('upper.1 = { R1 }\nlower.1 = { R1 }', music.map((notes, i) =>
        'upper.' + (i + 1) + ' = { ' + notes + ' }\nlower.' + (i + 1) + ' = { R1 }').join('\n'))
      .replace(/\\(upper|lower)\.1 \|/g, (_, staff) => music.map((_, i) =>
        (staff === 'upper' ? labels[i] || '' : '') + '\\' + staff + '.' + (i + 1) + ' |').join(' '))
  }
  const original = score([first, first, text])
  const { $, window, until, key, read, editor, tool, session } = await openEditor(t, original)
  const { makeIndex } = require('../renderer/notation.js')
  const pages = $('#pages')
  const width = 1680, height = width * 297 / 210
  const rect = { x: 0, y: 0, left: 0, top: 0, right: width, bottom: height, width, height }
  pages.getBoundingClientRect = () => rect
  Object.defineProperties(pages, { clientWidth: { value: width }, clientHeight: { value: height } })
  let captured
  pages.hasPointerCapture = id => id === captured
  pages.setPointerCapture = id => { captured = id }
  pages.releasePointerCapture = () => { captured = null }
  window.document.elementFromPoint = () => $('.paper')
  async function draw() {
    const source = await read()
    const ix = makeIndex({ ...await engrave(source), summary: await inspect(source) }, await listEvents(source))
    const paper = $('.paper')
    paper.getBoundingClientRect = () => rect
    const sign = n => ix.marks[0].find(m => m.role === 'rehearsal' && m.event.bar === String(n)).anchor
    const head = (n, index, staff = 'upper') => ix.byID.get('n:' + staff + '.' + n + ':' + index).heads[0]
    function emit(type, point, altKey) {
      const e = new window.MouseEvent(type, { bubbles: true, clientX: (point.left + point.width / 2) * width,
        clientY: (point.top + point.height / 2) * height, altKey })
      Object.defineProperties(e, { pointerId: { value: 1 }, isPrimary: { value: true } })
      paper.dispatchEvent(e)
    }
    function drag(origin, target, altKey, ghost) {
      emit('pointerdown', sign(origin), altKey)
      emit('pointermove', target, altKey)
      assert.match($('.dropGhost').textContent, ghost)
      const marker = !!$('.dropHalo.barStart')
      emit('pointerup', target, altKey)
      assert.equal($('.dropGhost'), null)
      emit('click', target, altKey)
      return marker
    }
    return { sign, head, drag }
  }
  async function selected(bar, letter) {
    await until(() => editor.editPoint()?.bar === String(bar) && editor.editPoint()?.index === 0 &&
      $('#editStrip').getAttribute('aria-busy') === 'false' && $('.markBox') &&
      tool('changeSignature').textContent === letter, 'Probenzeichen ' + letter + ' in Takt ' + bar)
  }
  const a = await draw()
  assert.equal(a.drag(1, a.head(4, 0, 'lower'), false, /Kein Ziel/), false)
  assert.equal(await read(), original)
  assert.equal(a.drag(1, a.head(4, 1), false, /Takt 4/), true)
  await selected(4, 'B')
  const moved = score([null, first, text, first])
  assert.equal(await read(), moved)
  const b = await draw()
  assert.equal(b.drag(4, b.sign(3), false, /Alt zum Tauschen/), false)
  assert.equal(await read(), moved)
  assert.equal(b.drag(4, b.sign(3), true, /B ⇄ Trio/), true)
  await selected(3, 'B')
  assert.match(tool('markNext').getAttribute('aria-label'), /Trio.*⇧ →/)
  assert.equal(tool('markPrev').disabled, true)
  assert.equal(await read(), score([null, first, first, text]))
  await key('ArrowRight')
  assert.match($('#editFeedback').textContent, /Trio/)
  assert.equal(await read(), score([null, first, first, text]))
  await key('ArrowRight', { shiftKey: true })
  await selected(4, 'B')
  assert.equal(await read(), moved)
  await key('ArrowRight')
  await selected(5, 'B')
  assert.equal(await read(), score([null, first, text, null, first]))
  assert.equal(tool('markNext').disabled, true)
  assert.match(tool('markPrev').title, /Takt 4/)
  tool('markPrev').click()
  await selected(4, 'B')
  assert.equal(await read(), moved)
  const saved = await session.historyState()
  await session.restore(saved.previous, saved.hash)
  await until(() => editor.editPoint()?.bar === '5', 'Rückgängig zum fünften Takt')
  assert.equal(await read(), score([null, first, text, null, first]))
})
