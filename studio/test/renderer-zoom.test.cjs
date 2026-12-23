'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { openEditor } = require('./renderer-fixture.cjs')

test('score zoom · a pinch stays under the pointer, scroll stays native and the dropdown cancels pending gestures', async t => {
  const source = emptyScore('empty', 'Zoom').replace('{ R1 }', "{ c'1 }")
  const { $, window, until, read, editor } = await openEditor(t, source)
  const pages = $('#pages'), sheet = $('.paper'), preset = $('#zoomPreset')
  const point = editor.editPoint()
  // jsdom has no layout engine. Model the page margins and scroll offsets
  // so the coordinate correction is checked without Chromium.
  Object.defineProperties(pages, { clientWidth: { value: 780 }, clientHeight: { value: 620 } })
  pages.getBoundingClientRect = () => ({ top: 60, left: 80, right: 860, bottom: 680, width: 780, height: 620 })
  const width = () => parseFloat(pages.style.getPropertyValue('--paper'))
  sheet.getBoundingClientRect = () => ({
    left: 104 - pages.scrollLeft, top: 84 - pages.scrollTop, width: width(), height: width() * 1.4,
  })
  function choose(value) {
    preset.value = value
    preset.dispatchEvent(new window.Event('change'))
  }
  choose('125')
  const initial = width()
  assert.ok(initial > 0)
  pages.scrollLeft = 110
  pages.scrollTop = 470
  const clientX = 497, clientY = 399
  function location() {
    const rect = sheet.getBoundingClientRect()
    return [(clientX - rect.left) / rect.width, (clientY - rect.top) / rect.height]
  }
  function wheel(deltaY, ctrlKey = true) {
    const input = new window.WheelEvent('wheel', { clientX, clientY, deltaY, ctrlKey, cancelable: true, bubbles: true })
    sheet.dispatchEvent(input)
    return input.defaultPrevented
  }
  const start = location()
  assert.equal(wheel(-10, false), false)
  assert.equal(width(), initial)
  assert.equal(wheel(-7), true)
  assert.equal(wheel(-9), true)
  await until(() => width() > initial, 'Pinch frame')
  assert.equal(preset.value, 'current')
  assert.equal(preset.selectedOptions[0].text, $('#scale').textContent)
  for (const [i, coordinate] of location().entries()) assert.ok(Math.abs(coordinate - start[i]) < 1e-8)
  wheel(-15)
  choose('width')
  await new Promise(resolve => window.requestAnimationFrame(resolve))
  assert.equal(width(), 732)
  assert.equal(preset.value, 'width')
  assert.deepEqual(editor.editPoint(), point)
  assert.equal(await read(), source)
})
