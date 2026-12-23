'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { JSDOM } = require('jsdom')
const { inspect, engrave } = require('../engine.cjs')
const { emptyScore } = require('../templates.cjs')
const { listEvents } = require('../edit.cjs')
const { makeIndex } = require('../renderer/notation.js')
const { barGrid } = require('../renderer/bar-selection.js')

const { window } = new JSDOM(`
  <select id="theme"><option>system</option><option></option><option></option></select>
  <button id="lang"></button><button id="appearance"></button>
  <dialog id="modal"><h2 id="modalTitle"></h2><section id="dialogBody"></section></dialog>`,
{ url: 'https://studio.invalid/' })
window.localStorage.language = 'de'
window.studio = { appearance: async () => {} }
for (const name of ['window', 'document', 'Option', 'localStorage']) globalThis[name] = window[name]
globalThis.matchMedia = () => ({ addEventListener() {} })
window.HTMLDialogElement.prototype.showModal = function () { this.open = true }
window.HTMLDialogElement.prototype.close = function () { this.open = false }
test.after(() => window.close())

const { arrangeStavesDialog } = require('../renderer/arrange-staves.js')
const { dismiss, localize } = require('../renderer/ui.js')
const field = key => document.getElementById('arrange' + key)
const click = key => field(key).click()
function choose(key, value) {
  field(key).value = String(value)
  field(key).dispatchEvent(new window.Event('change', { bubbles: true }))
}
const pitches = (side = 'After') => Array.from(field('Rows').querySelectorAll('.arrange' + side), n => n.textContent)

async function quartet(...bars) {
  const names = ['violinOne', 'violinTwo', 'violaPart', 'celloPart']
  const definitions = bars.flatMap((music, k) =>
    names.map((name, i) => name + '.' + (k + 1) + ' = { ' + (music[i] ?? 'R1') + ' }'))
  let source = emptyScore('quartet', 'Streichquartett')
    .replace(names.map(name => name + '.1 = { R1 }').join('\n'), definitions.join('\n'))
  for (const name of names)
    source = source.replace('\\' + name + '.1 |', bars.map((_, k) => '\\' + name + '.' + (k + 1) + ' |').join(' '))
  const [summary, { pages }, events] = await Promise.all([inspect(source), engrave(source), listEvents(source)])
  return barGrid(summary, makeIndex({ pages, summary }, events), events[0]?.hiddenRests)
}

function open(grid, top, bottom = top, review) {
  const range = grid.select({ k: grid.labels.length - 1, row: bottom }, { k: 0, row: top })
  const calls = []
  arrangeStavesDialog({ grid, range, review: review || (async (operation, block, back, active) => {
    calls.push({ operation, block, back, active, opened: active() })
    dismiss()
  }), errorText: e => e.message })
  return calls
}

test('distribute unsorted heads from top to bottom and keep the chosen onset across preview', async () => {
  const grid = await quartet(["<c' g' e'>2 <d' fs'>2"], ["<ef' b'>1"])
  const calls = open(grid, 0)
  assert.equal(field('Operation').value, 'explode')
  assert.equal(field('Bottom').value, '1')
  assert.equal(field('Review').disabled, true)
  assert.match(field('Error').textContent, /mindestens 3 Zeilen/)
  choose('Bottom', 2)
  assert.equal(field('Error').textContent, '')
  assert.deepEqual(pitches('Before'), ['C4 G4 E4', 'Pause', 'Pause'])
  assert.deepEqual(pitches(), ['G4', 'E4', 'C4'])
  assert.equal(field('Previous').disabled, true)
  click('Next')
  assert.deepEqual(pitches(), ['F♯4', 'D4', 'Pause'])
  assert.match(document.querySelector('.arrangeHeader').textContent, /Zählzeit 3/)
  click('Next')
  assert.deepEqual(pitches(), ['H4', 'E♭4', 'Pause'])
  assert.equal(field('Next').disabled, true)
  click('Previous')
  field('Bottom').dispatchEvent(new window.KeyboardEvent('keydown', { key: 'Enter', metaKey: true, bubbles: true }))
  const call = calls[0]
  assert.equal(call.operation, 'explode')
  assert.equal(call.opened, true)
  assert.deepEqual(call.block.streams, ['violinOne', 'violinTwo', 'violaPart'])
  assert.deepEqual([call.block.bar, call.block.endBar], ['1', '2'])
  assert.deepEqual(call.block.events[0].pitches, ["c'", "g'", "e'"])
  call.back()
  assert.equal(call.active(), false)
  assert.equal(document.activeElement, field('Review'))
  assert.equal(field('Bottom').value, '2')
  assert.deepEqual(pitches(), ['F♯4', 'D4', 'Pause'])
  choose('Operation', 'implode')
  assert.match(field('Error').textContent, /Einzeltöne/)
  click('Cancel')
  assert.equal(calls.length, 1)
})

test('combine independent notes including crossings, rests and a silent top staff', async () => {
  const grid = await quartet([null, "e'2 b'2", "g'2 r2", 'c2 g2'])
  const calls = open(grid, 3)
  assert.equal(field('Top').value, '2')
  assert.equal(field('Bottom').value, '3')
  assert.equal(field('Operation').value, 'implode')
  choose('Top', 0)
  assert.deepEqual(pitches('Before'), ['Pause', 'E4', 'G4', 'C3'])
  assert.deepEqual(pitches(), ['G4 E4 C3', 'Pause', 'Pause', 'Pause'])
  click('Next')
  assert.deepEqual(pitches(), ['H4 G3', 'Pause', 'Pause', 'Pause'])
  click('Review')
  assert.equal(calls[0].operation, 'implode')
  assert.deepEqual(calls[0].block.streams, ['violinOne', 'violinTwo', 'violaPart', 'celloPart'])
})

test('matching triplets keep their fractional beat even when the principal staff rests', async () => {
  const grid = await quartet(["\\tuplet 3/2 { c''8 r8 b'8 } r2.", "\\tuplet 3/2 { g'8 a'8 e'8 } r2."])
  open(grid, 0, 1)
  assert.equal(field('Review').disabled, false)
  click('Next')
  assert.deepEqual(pitches('Before'), ['Pause', 'A4'])
  assert.deepEqual(pitches(), ['A4', 'Pause'])
  assert.match(document.querySelector('.arrangeHeader').textContent, /Zählzeit 1 \+ 1\/3/)
})

test('never offer to overwrite a marked rest or merge incompatible rhythms and unisons', async () => {
  const grid = await quartet(["<c' g'>1", 'r1\\p', "cs'2 d'2", "df'2 e'2"])
  open(grid, 0)
  assert.match(field('Error').textContent, /Violin II.*freie Pausen/)
  choose('Top', 2)
  assert.match(field('Error').textContent, /Partiturreihenfolge/)
  choose('Bottom', 3)
  choose('Operation', 'implode')
  assert.match(field('Error').textContent, /klingen gleich/)
  assert.equal(field('Review').disabled, true)
  open(await quartet(["c'2 d'2", "g'1"]), 0, 1)
  assert.match(field('Error').textContent, /Rhythmus/)
  assert.equal(field('Review').disabled, true)
})

test('reject oversized groups, percussion, parallel voices and invisible rests before preview', async () => {
  const parts = Array.from({ length: 5 }, (_, i) => ({ streams: ['line' + i] }))
  const ordered = parts.map(({ streams: [stream] }, i) => ({
    stream, staff: {}, page: 0, bar: '1', box: { k: 0 }, pitches: [], freeRest: true,
    ...[{}, { voiceCount: 2 }, {}, {}, { drums: [] }][i],
  }))
  const grid = barGrid({ barLabels: ['1'], parts }, { ordered }, [{ stream: 'line2', bar: '1' }])
  const calls = open(grid, 0, 4)
  assert.match(field('Error').textContent, /zwei bis vier/)
  choose('Bottom', 1)
  assert.match(field('Error').textContent, /einer Stimme/)
  choose('Bottom', 4)
  choose('Top', 3)
  assert.match(field('Error').textContent, /Schlagzeug/)
  choose('Top', 2)
  choose('Bottom', 3)
  assert.match(field('Error').textContent, /Pausen.*ein/)
  click('Review')
  assert.equal(calls.length, 0)
})

test('English dialog keeps backend errors local and ignores an abandoned preview', async () => {
  localize(true)
  const grid = await quartet(["<c' b'>1"])
  let reject
  open(grid, 0, 1, () => new Promise((resolve, fail) => { reject = fail }))
  assert.deepEqual(pitches(), ['B4', 'C4'])
  assert.equal(field('Review').textContent, 'Preview')
  click('Review')
  reject(new Error('A tie crosses the selection boundary.'))
  await Promise.resolve()
  assert.match(field('Error').textContent, /tie crosses/)
  click('Review')
  document.getElementById('modal').dispatchEvent(new window.Event('cancel'))
  open(grid, 0, 1)
  reject(new Error('Obsolete preview'))
  await Promise.resolve()
  assert.equal(field('Error').textContent, '')
  click('Cancel')
  localize(true)
})
