'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { engrave, inspect } = require('../engine.cjs')
const { creditAnchors, creditAt, instrumentAnchors } = require('../renderer/credits.js')

async function score(source) {
  const [summary, { pages }] = await Promise.all([inspect(source), engrave(source)])
  return { summary, pages, svg: pages[0].svg, names: instrumentAnchors(pages[0].svg, summary) }
}

function assertHits(sheet, names) {
  const all = [...creditAnchors(sheet.svg), ...names]
  for (const a of all) {
    assert.ok(a.left >= 0 && a.top >= 0 && a.width > 0 && a.height > 0)
    assert.ok(a.left + a.width < 1 && a.top + a.height < 1)
    for (const width of [400, 980, 2400]) {
      const height = width * sheet.height_mm / sheet.width_mm
      for (const fraction of [.05, .5, .95]) {
        const x = width * (a.left + fraction * a.width), y = height * (a.top + a.height / 2)
        assert.equal(creditAt(all, x / width, y / height), a)
      }
    }
  }
  for (const a of sheet.anchors)
    assert.equal(creditAt(all, a.left + a.width / 2, a.top + a.height / 2), undefined)
}

test('a piano brace targets its upper stream, including escaped characters and non-ASCII names', async () => {
  const source = emptyScore('piano', 'Duo').replace('Piano"', 'Flügel & Co. \\"1\\""')
  const { names, pages } = await score(source)
  assert.deepEqual(names.map(a => [a.a, a.stream]), [['g:0/name', 'upper']])
  const [upper, lower] = pages[0].anchors.filter(a => a.role === 'rest')
  assert.ok(upper.top < names[0].top && names[0].top + names[0].height < lower.top)
  assertHits(pages[0], names)
  assert.deepEqual((await score(emptyScore('empty', 'Untitled'))).names, [])
})

test('identically named pianos are resolved by their actual braces and staff spans', async () => {
  const second = s => s.replaceAll('upper', 'trebleTwo').replaceAll('lower', 'bassTwo').replace(' \\tempo 4 = 96', '')
  const source = emptyScore('piano', 'Duo')
    .replace(/^upper\.1 [^\n]+\nlower\.1 [^\n]+/m, bars => bars + '\n' + second(bars))
    .replace(/^upper = \{[\s\S]*?lower = \{[\s\S]*?^\}/m, body => body + '\n' + second(body))
    .replace(/^  \\new PianoStaff[\s\S]*?^  >>/m, staff => '  <<\n' + staff + '\n' + second(staff) + '\n  >>')
  const { names, pages, svg, summary } = await score(source)
  assert.deepEqual(names.map(a => [a.a, a.stream]), [['g:0/name', 'upper'], ['g:1/name', 'trebleTwo']])
  assertHits(pages[0], names)
  const swapped = svg.replace(/g:([01])\/name/g, (_, n) => 'g:' + (1 - n) + '/name')
  assert.deepEqual(instrumentAnchors(swapped, summary), [])
})

test('all orchestral name anchors follow the printed staff order across brackets', async () => {
  const { names, pages, summary } = await score(emptyScore('orchestra', 'Orchestra'))
  assert.equal(names.length, 30)
  assert.deepEqual(names.map(a => a.a), summary.parts.map((_, i) => 's:' + i + '/name'))
  assert.deepEqual(names.map(a => a.stream), summary.parts.map(p => p.streams[0]))
  const firstRest = new Map(pages[0].anchors.filter(a => a.role === 'rest').map(a => [a.a, a]))
  for (const a of names) {
    const rest = firstRest.get('n:' + a.stream + '.1:0')
    assert.ok(a.left + a.width < rest.left)
    assert.ok(Math.abs(a.top + a.height / 2 - rest.top) < a.height)
  }
  assertHits(pages[0], names)
})

test('jazz names and abbreviations stay clickable on every system, including later pages', async () => {
  const bars = Array.from({ length: 40 }, (_, i) => i + 1)
  const source = emptyScore('jazz', 'Night')
    .replace(/(?:^\w+\.1 = (?:\\drummode )?\{ R1 \}\n)+/m, block =>
      bars.map(n => block.replaceAll('.1 =', '.' + n + ' =')
        .replace('\\drummode { R1 }', '\\drummode { bd4 sn4 bd4 sn4 }')
        .replaceAll('{ R1 }', "{ c'4 d'4 e'4 f'4 }")).join(''))
    .replace(/\\(\w+)\.1 \|/g, (_, stream) => bars.map(n => '\\' + stream + '.' + n + ' |').join(' '))
  const { pages, summary } = await score(source)
  assert.ok(pages.length > 1)
  const ids = ['s:0', 's:1', 'g:1', 's:4', 's:5']
  const streams = ['trumpetPart', 'tenorSax', 'upper', 'bassPart', 'drumPart']
  for (const page of pages) {
    const systems = [...page.svg.matchAll(/<g class="system" data-system="(\d+)"/g)]
    const names = instrumentAnchors(page.svg, summary)
    assert.deepEqual(names.map(a => a.a), systems.flatMap(([, n]) => ids.map(id => id + (+n ? '/short' : '/name'))))
    assert.deepEqual(names.map(a => a.stream), systems.flatMap(() => streams))
    assert.ok(names.every((a, i) => !i || names[i - 1].top + names[i - 1].height < a.top))
    assertHits(page, names)
  }
})

test('mismatched names, stale part lists, absent braces and missing glyphs do not redirect to another player', async () => {
  const { svg, summary, names } = await score(emptyScore('jazz', 'Night'))
  const piano = names.find(a => a.stream === 'upper')
  const noPiano = names.filter(a => a !== piano)
  for (const invalid of [
    svg.replace('g:1/name', 'g:0/name'), // the wind bracket
    svg.replace('g:1/name', 's:2/name'), // a single staff of the pair
    svg.replace('aria-label="Piano"', 'aria-label="Organ"'),
    svg.replace('data-role="brace"', 'data-role="bracket"'),
    svg.replace(/(data-a="g:1\/name" [^>]+><use href=")#\w+/, '$1#tMissing'),
    svg.replace(/(data-a="g:1\/name" [^>]+translate\([-\d.]+ )[\d.]+/, '$1-5'),
  ]) assert.deepEqual(instrumentAnchors(invalid, summary), noPiano)
  assert.deepEqual(instrumentAnchors(svg, {}), [])
  assert.deepEqual(instrumentAnchors(svg.replace(/viewBox="[^"]+"/, 'viewBox="0 0 0 0"'), summary), [])
  const stale = structuredClone(summary)
  stale.parts[2].streams.reverse()
  assert.deepEqual(instrumentAnchors(svg, stale), noPiano)
  const collision = [piano, { ...piano, stream: 'trumpetPart' }]
  assert.equal(creditAt(collision, piano.left + piano.width / 2, piano.top + piano.height / 2), undefined)
})
