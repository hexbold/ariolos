'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { editSettings } = require('../score-settings.cjs')
const { engrave } = require('../engine.cjs')
const { creditAnchors, creditAt } = require('../renderer/credits.js')

async function pages(fields = {}, count = 1) {
  const score = emptyScore('empty', 'Abendlied')
    .replace('melody.1 = { R1 }', Array.from({ length: count }, (_, i) =>
      'melody.' + (i + 1) + " = { c'4 d'4 e'4 f'4 }").join('\n'))
    .replace('\\melody.1 |', Array.from({ length: count }, (_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
  const { source } = await editSettings(score, { action: 'settings', subtitle: 'Für eine Stimme',
    poet: 'H. Heine', composer: 'Franz Schubert', opus: 'Op. 12 Nr. 3', ...fields })
  return (await engrave(source)).pages
}

test('all five printed page headings resolve independently, including quoted names at score zoom', async () => {
  const [page] = await pages({ title: 'Étude "A" & <B>', subtitle: 'Frühling · Étude' })
  const rows = creditAnchors(page.svg)
  assert.deepEqual(rows.map(a => a.a), ['h:title', 'h:subtitle', 'h:poet', 'h:composer', 'h:opus'])
  const [title, subtitle, poet, composer, opus] = rows
  assert.ok(title.top < subtitle.top && subtitle.top < poet.top && composer.top < opus.top)
  assert.ok(poet.left + poet.width < composer.left)
  for (const a of rows) {
    assert.ok(a.width > 0 && a.height > 0 && a.top + a.height < page.measures[0].top)
    for (const width of [400, 980, 2400]) {
      const height = width * page.height_mm / page.width_mm
      for (const portion of [.05, .5, .95]) {
        const x = width * (a.left + portion * a.width), y = height * (a.top + a.height / 2)
        assert.equal(creditAt(rows, x / width, y / height), a)
      }
    }
  }
  assert.equal(creditAt(rows, .5, poet.top + poet.height / 2), undefined)
  assert.equal(creditAt(rows, .5, (title.top + title.height + subtitle.top) / 2), undefined)
  for (const a of page.anchors) assert.equal(creditAt(rows, a.left + a.width / 2, a.top + a.height / 2), undefined)
})

test('wrapped subtitles have separate hit areas, with no assumed header on later pages', async () => {
  const [first, ...later] = await pages({
    subtitle: 'Ein Lied für alle Menschen in der Stadt, auf dem Land und auf den sieben Weltmeeren, mit Klavierbegleitung und Gesang',
  }, 160)
  const rows = creditAnchors(first.svg)
  const lines = rows.filter(a => a.field === 'subtitle')
  assert.ok(lines.length > 1)
  for (const line of lines)
    assert.equal(creditAt(rows, line.left + line.width / 2, line.top + line.height / 2), line)
  const [a, b] = lines
  assert.equal(creditAt(rows, .5, (a.top + a.height + b.top) / 2), undefined)
  assert.ok(later.length)
  for (const page of later) assert.deepEqual(creditAnchors(page.svg), [])
})

test('missing glyphs, unsupported header roles and ambiguous overlaps never redirect to a different setting', async () => {
  const [{ svg }] = await pages({ subtitle: '', poet: '', composer: '', opus: '' })
  const [title] = creditAnchors(svg)
  assert.equal(title.field, 'title')
  assert.deepEqual(creditAnchors(svg.replace('h:title', 'h:piece')), [])
  assert.deepEqual(creditAnchors(svg.replace('data-role="title"', 'data-role="text"')), [])
  assert.deepEqual(creditAnchors(svg.replace('class="page-items"', 'class="system"')), [])
  assert.deepEqual(creditAnchors(svg.replace(/viewBox="[^"]+"/, 'viewBox="0 0 0 0"')), [])
  assert.deepEqual(creditAnchors(svg.replace(/(<g data-role="title" [^>]+><use href=")#\w+/, '$1#tMissing')), [])
  const overlap = [title, { ...title, field: 'poet', a: 'h:poet' }]
  assert.equal(creditAt(overlap, title.left + title.width / 2, title.top + title.height / 2), undefined)
  assert.equal(creditAt(overlap, NaN, NaN), undefined)
})
