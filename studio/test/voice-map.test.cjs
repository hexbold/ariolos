'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { JSDOM } = require('jsdom')
const { barGrid } = require('../renderer/bar-selection.js')

const { window } = new JSDOM(`
  <select id="theme"><option>system</option><option></option><option></option></select>
  <button id="lang"></button><button id="appearance"></button>
  <dialog id="modal"><h2 id="modalTitle"></h2><section id="dialogBody"></section></dialog>`,
{ url: 'https://studio.invalid/' })
window.localStorage.language = 'en'
window.studio = { appearance: async () => {} }
for (const name of ['window', 'document', 'Option', 'localStorage']) globalThis[name] = window[name]
globalThis.matchMedia = () => ({ addEventListener() {} })
window.HTMLDialogElement.prototype.showModal = function () { this.open = true }
window.HTMLDialogElement.prototype.close = function () { this.open = false }
test.after(() => window.close())

const { voiceMapDialog } = require('../renderer/voice-map.js')
const { dismiss, localize } = require('../renderer/ui.js')
const field = key => document.getElementById('voiceMap' + key)
const click = key => field(key).click()
function choose(key, value) {
  const node = field(key)
  node.value = String(value)
  node.dispatchEvent(new window.Event('change', { bubbles: true }))
}

// One row per staff. A negative voice count describes spacer-only voices.
function makeGrid(...rows) {
  const barLabels = rows[0].map((_, i) => String(i + 1))
  const parts = rows.map((_, i) => ({ streams: ['line' + i] }))
  const ordered = [], barCells = new Map(), hidden = []
  rows.forEach((staff, row) => staff.forEach((count, k) => {
    const stream = parts[row].streams[0], bar = barLabels[k]
    const event = { stream, bar, page: 0, staff: {}, box: { k } }
    if (count === 'drums') ordered.push({ ...event, drums: [] })
    else if (count === 1) ordered.push(event)
    else if (count > 1) ordered.push({ ...event, voice: 1, voiceCount: count })
    else {
      barCells.set(stream + '.' + bar, event)
      for (let voice = 1; voice <= -count; voice++) hidden.push({ stream, bar, voice })
    }
  }))
  return barGrid({ barLabels, parts }, { ordered, barCells }, hidden)
}

function open(grid, from, to, { operation = 'place', review, length = 1, height = 1 } = {}) {
  const block = ([k, row = 0]) => {
    const { events, bands, ...bounds } = grid.select({ k, row }, { k: k + length - 1, row: row + height - 1 })
    return bounds
  }
  const calls = []
  voiceMapDialog({ grid, source: block(from), destination: block(to), operation,
    review: review || (async (action, voices, back, active) => {
      assert.equal(active(), true)
      calls.push({ action, voices, back, active })
      dismiss()
    }), errorText: e => e.message })
  return calls
}

test('default transfers the written block, explicit mappings survive a preview round trip', () => {
  const calls = open(makeGrid([2, 1]), [0], [1])
  assert.equal(field('All').checked, true)
  assert.equal(document.activeElement, field('All'))
  click('Review')
  assert.equal(calls[0].action, 'place')
  assert.equal(calls[0].voices, undefined)
  calls[0].back()
  click('From1')
  assert.equal(field('All').checked, false)
  assert.equal(field('To1').disabled, true)
  choose('To2', 1)
  choose('Operation', 'move')
  field('From2').dispatchEvent(new window.KeyboardEvent('keydown', { key: 'Enter', ctrlKey: true, bubbles: true }))
  assert.equal(calls[1].action, 'move')
  assert.deepEqual(calls[1].voices, [{ from: 2, to: 1 }])
  calls[1].back()
  assert.equal(calls[1].active(), false)
  assert.equal(field('From1').checked, false)
  assert.equal(field('To2').value, '1')
  assert.equal(field('Operation').value, 'move')
  assert.equal(document.activeElement, field('Review'))
  click('All')
  assert.equal(field('From1').checked, true)
  assert.equal(field('To2').value, '2')
  click('Review')
  assert.equal(calls[2].voices, undefined)
})

test('only voices present in every selected cell can be mapped, including hidden voices', () => {
  const calls = open(makeGrid([4, 3, 1, 2], [3, -2, 2, 2]), [0], [2], { length: 2, height: 2 })
  click('All')
  assert.equal(field('From2').checked, true)
  for (const n of [3, 4]) {
    assert.equal(field('From' + n).disabled, true)
    assert.equal(field('To' + n).disabled, true)
  }
  choose('Operation', 'exchange')
  assert.match(field('Error').textContent, /Voice 2 must exist/)
  assert.equal(field('Review').disabled, true)
  choose('Operation', 'place')
  click('Review')
  assert.deepEqual(calls[0].voices, [{ from: 1, to: 1 }, { from: 2, to: 2 }])
})

test('reject empty, duplicate or gapped mappings and allow creating several voices together', () => {
  const calls = open(makeGrid([2, 1]), [0], [1])
  choose('To1', 2)
  assert.equal(field('All').checked, false)
  assert.match(field('Error').textContent, /different destination/)
  assert.equal(field('To2').getAttribute('aria-invalid'), 'true')
  click('From2')
  click('From1')
  assert.match(field('Error').textContent, /at least one/)
  click('From2')
  choose('To2', 3)
  assert.match(field('Error').textContent, /Voice 2 is missing/)
  click('Review')
  assert.equal(calls.length, 0)
  click('From1')
  assert.equal(field('Error').textContent, '')
  click('Review')
  assert.deepEqual(calls[0].voices, [{ from: 1, to: 2 }, { from: 2, to: 3 }])
})

test('overlapping blocks require disjoint voices only on shared staves', () => {
  const grid = makeGrid([2, 2, 2], [1, 1, 1])
  const calls = open(grid, [0], [1], { length: 2, operation: 'exchange' })
  assert.equal(field('Review').disabled, true)
  click('From2')
  assert.match(field('Error').textContent, /overlapping bars/)
  choose('To1', 2)
  click('Review')
  assert.deepEqual(calls[0].voices, [{ from: 1, to: 2 }])
  const same = open(grid, [0], [0])
  click('From1')
  choose('To2', 1)
  click('Review')
  assert.deepEqual(same[0].voices, [{ from: 2, to: 1 }])
  const other = open(grid, [0], [0, 1])
  click('Review')
  assert.equal(other[0].voices, undefined)
})

test('percussion and unknown source voices offer complete bars only', () => {
  for (const counts of [['drums', 1], [1, 'drums'], [0, 1]]) {
    const calls = open(makeGrid(counts), [0], [1])
    assert.equal(field('All').disabled, true)
    assert.equal(field('From1'), null)
    click('Review')
    assert.equal(calls[0].voices, undefined)
  }
})

test('translated errors allow retry, discarded previews never affect the next dialog', async () => {
  localize(true)
  const grid = makeGrid([1, 1])
  let pending
  open(grid, [0], [1], { review: () => new Promise((resolve, reject) => { pending = reject }) })
  assert.equal(field('Review').textContent, 'Vorschau')
  choose('To1', 3)
  assert.match(field('Error').textContent, /Stimme 2/)
  choose('To1', 2)
  click('Review')
  pending(new Error('Ungültiger Takt'))
  await Promise.resolve()
  assert.equal(field('Error').textContent, 'Ungültiger Takt')
  assert.equal(field('To1').value, '2')
  click('Review')
  document.getElementById('modal').dispatchEvent(new window.Event('cancel'))
  const next = open(grid, [0], [1])
  pending(new Error('Veraltete Vorschau'))
  await Promise.resolve()
  assert.equal(field('Error').textContent, '')
  click('Cancel')
  assert.equal(next.length, 0)
  assert.equal(document.getElementById('modal').open, false)
  localize(true)
})
