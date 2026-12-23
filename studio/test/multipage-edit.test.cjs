'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { engrave, inspect, exportScore, playback } = require('../engine.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { previewEdit } = require('../session.cjs')
const { parseMidi } = require('../renderer/player-midi.js')
const { makeIndex, hitObject } = require('../renderer/notation.js')

// Only the uncompressed page content streams produced by ariolos-engrave.
// Follow the PDF page tree's order, not the physical order of objects.
function printPages(pdf) {
  const raw = pdf.toString('latin1')
  const tree = /\/Type \/Pages\s+\/Kids \[([^\]]+)\]\s+\/Count (\d+)/.exec(raw)
  assert.ok(tree)
  const ids = Array.from(tree[1].matchAll(/(\d+) 0 R/g), m => m[1])
  assert.equal(ids.length, Number(tree[2]))
  function object(id) {
    const start = raw.indexOf('\n' + id + ' 0 obj\n')
    assert.ok(start > 0)
    return raw.slice(start, raw.indexOf('\nendobj', start))
  }
  return ids.map(id => {
    const content = /\/Contents (\d+) 0 R/.exec(object(id))
    return /\nstream\n([\s\S]+?)\nendstream/.exec(object(content[1]))[1]
  })
}

// PDF uses three decimal places, SVG two. Check every music glyph in
// drawing order, the positions of the lyrics and each Bezier control point.
function comparePage(svg, pdf) {
  const near = (a, b) => assert.ok(Math.abs(a - b) <= 0.006, a + ' vs ' + b)
  assert.deepEqual(Array.from(pdf.matchAll(/\/G(\w+) Do/g), m => m[1]),
    Array.from(svg.matchAll(/<use href="#emm(\w+)"/g), m => m[1]))
  const words = [...svg.matchAll(/<g data-role="lyric" [^>]+transform="translate\(([\d.-]+) ([\d.-]+)\) scale\(([\d.]+)\)"/g)]
  assert.ok(words.length)
  const printed = [...pdf.matchAll(/\/T\d+ ([\d.]+) Tf\n1 0 0 -1 ([\d.-]+) ([\d.-]+) Tm\n\[[^\n]+\] TJ/g)]
    .filter(m => m[1] === words[0][3])
  assert.equal(printed.length, words.length)
  for (const [i, [, x, y]] of words.entries()) {
    near(printed[i][2], x)
    near(printed[i][3], y)
  }
  const curves = Array.from(svg.matchAll(/<path d="([^"]+)" data-role="(?:slur|tie)"/g), m => m[1])
    .flatMap(path => Array.from(path.matchAll(/C([\d. -]+)/g), m => m[1].split(' '))).flat()
  const points = Array.from(pdf.matchAll(/^([\d. -]+) c$/gm), m => m[1].split(' ')).flat()
  assert.equal(points.length, curves.length)
  for (const [i, coordinate] of curves.entries()) near(points[i], coordinate)
}

async function compare(source, change) {
  const { pages } = await previewEdit(source, change, { pages: true })
  const { source: after } = await previewEdit(source, change)
  const summary = await inspect(after)
  const events = await listEvents(after)
  const index = makeIndex({ pages, summary }, events)
  assert.ok(pages.length > 1)
  assert.deepEqual(pages.flatMap(p => p.measures.map(m => String(m.n))), summary.barLabels)
  assert.equal(index.ordered.length, events.length)
  const printed = printPages(await exportScore(after, 'pdf'))
  assert.equal(printed.length, pages.length)
  for (const [i, page] of pages.entries()) comparePage(page.svg, printed[i])
  return { after, pages, index }
}

const insert = { action: 'bars', operation: 'insert', stream: 'vocals', bar: '1', count: 3 }
function band() {
  const streams = ['vocals', 'tenorSax', 'upper', 'lower', 'bassPart', 'drumPart']
  const bars = Array.from({ length: 24 }, (_, i) => i + 1)
  const lyrics = bars.map(n => n === 24 ? 'Schluss' : ['So', 'Fa', 'La', 'Ti'][n % 4])
  const definitions = bars.flatMap(n => {
    const music = [["g'1", "c'1", "d'1", "e'1"][n % 4], n === 24 ? "c'1" : "d'4 e'4 g'4 a'4",
      n === 24 ? "<c' e' g'>1" : "<d' fs'>2 <g' b'>2", 'c1', 'c2 g2', n === 24 ? '<sn cymc>1' : '<bd hh>4 hh4 <sn hh>4 hho4']
    return streams.map((stream, j) => stream + '.' + n + ' = ' +
      (stream === 'drumPart' ? '\\drummode ' : '') + '{ ' + music[j] + ' }')
  })
  let score = emptyScore('jazz', 'Mélodie').replaceAll('trumpetPart', 'vocals')
    .replace(/vocals\.1 = [\s\S]*?drummode \{ R1 \}/, definitions.join('\n') + '\n\nverseOne = \\lyricmode { ' + lyrics.join(' ') + ' }')
    .replace(/instrumentName = "Trumpet".*?} \\vocals/,
      'instrumentName = "Stimme" shortInstrumentName = "St." midiInstrument = "choir aahs" } ' +
      '\\new Voice = "singer" \\vocals\n      \\new Lyrics \\lyricsto "singer" \\verseOne')
  for (const stream of streams) score = score.replace('\\' + stream + '.1 |',
    bars.map(n => '\\' + stream + '.' + n + ' |').join(' '))
  return score
}

test('early bar insertion reflows a vocal score, a slur, a tie and drum heads across the printed page break', async () => {
  const initial = band()
  // Find the page boundary with the real fitter. Place both spans in bars
  // that will straddle that boundary after insertion.
  const trial = await previewEdit(initial, insert, { pages: true })
  const boundary = trial.pages[0].measures.at(-1).n
  const start = boundary - insert.count
  const source = initial.replace('tenorSax.' + start + " = { d'4", 'tenorSax.' + start + " = { d'4(")
    .replace('tenorSax.' + (start + 2) + " = { d'4 e'4 g'4 a'4", 'tenorSax.' + (start + 2) + " = { d'4 e'4 g'4 a'4)")
    .replace('lower.' + start + ' = { c1 }', 'lower.' + start + ' = { c1~ }')
  const before = await engrave(source)
  const { after, pages, index } = await compare(source, insert)
  assert.notEqual(before.pages[0].measures.at(-1).n, pages[0].measures.at(-1).n)
  assert.match(pages.at(-1).svg, /data-role="lyric" data-a="l:0:23" aria-label="Schluss"/)
  assert.equal(pages.flatMap(p => p.anchors.filter(a => a.role === 'lyric')).length, 24)
  for (const [role, stream] of [['slur', 'tenorSax'], ['tie', 'lower']]) {
    const parts = index.marks.flat().filter(m => m.role === role)
    assert.deepEqual(parts.map(m => m.page), [0, 1])
    for (const m of parts) {
      assert.equal(m.event.id, 'n:' + stream + '.' + boundary + ':0')
      assert.ok(m.editable && m.segments.length === 2)
      const xy = m.curve[Math.floor(m.curve.length / 2)]
      assert.ok(hitObject(index, m.page, ...xy, 1040, 1471)?.mark === m)
    }
  }
  const last = index.byID.get('n:drumPart.27:0')
  assert.equal(last.page, pages.length - 1)
  assert.deepEqual(last.drums, ['sn', 'cymc'])
  for (const [head, a] of last.heads.entries()) {
    const hit = hitObject(index, last.page, a.left + a.width / 2, a.top + a.height / 2, 1040, 1471)
    assert.ok(hit.event === last && hit.head === head)
  }
  const { midi, bar_map } = await playback(after)
  const drums = parseMidi(midi, bar_map).notes.filter(n => n.drum).slice(-2)
  assert.deepEqual(drums.map(n => [n.channel, n.key, n.time]), [38, 49].map(key => [9, key, bar_map.bars[26].seconds]))

  // The added rests shift written bar labels, but do not consume syllables.
  // Derive the edit address from the actual hit on page two.
  const lyrics = index.marks.flat().filter(m => m.role === 'lyric')
  assert.equal(lyrics.length, 24)
  const final = lyrics.at(-1), a = final.anchor
  assert.equal(final.page, 1)
  assert.equal(final.value, 'Schluss')
  const selected = hitObject(index, final.page, a.left + a.width / 2, a.top + a.height / 2, 1040, 1471)
  assert.ok(final.editable && selected?.mark === final)
  assert.equal(selected.event.id, 'n:vocals.27:0')
  assert.equal(selected.event.lyricIndex, 23)
  const { stream, bar, index: position } = selected.event
  const changed = await previewEdit(after, {
    action: 'lyrics', stream, bar, index: position, verse: selected.mark.verse, value: 'Ziel',
  })
  assert.deepEqual(changed.focus, { stream: 'vocals', bar: '27', index: 0, head: 0 })
  assert.equal(changed.source, after.replace('Schluss', 'Ziel'))
  assert.deepEqual((await playback(changed.source)).midi, midi)
  const updated = await engrave(changed.source)
  assert.match(updated.pages[1].svg, /data-role="lyric" data-a="l:0:23" aria-label="Ziel"/)
})

test('a shorter opening bar preserves the last sung syllable and its editable note on the final page', async () => {
  const ids = Array.from({ length: 64 }, (_, i) => 'melody.' + (i + 1))
  const score = emptyScore('empty', 'Strophe')
    .replace('melody.1 = { R1 }', ids.map((id, i) => id + ' = { ' + (i ? "c'4 d'4 e'4 f'4" : 'R1') + ' }').join('\n'))
    .replace('\\melody.1 |', ids.map((id, i) => (i === 1 ? '\\time 4/4 ' : '') + '\\' + id + ' |').join(' '))
  const { source } = await editScore(score, { action: 'lyrics', stream: 'melody', bar: '2', index: 0,
    verse: 1, text: 'Komm mit uns heut '.repeat(62) + 'bis an das Ziel' })
  const { after, pages, index } = await compare(source, {
    action: 'meterChange', stream: 'melody', bar: '1', index: 0, meter: '3/4',
  })
  assert.equal(after, source.replace('R1', 'R2.').replace('\\time 4/4', '\\time 3/4'))
  const lyrics = index.marks.flat().filter(m => m.role === 'lyric')
  assert.equal(lyrics.length, 252)
  const last = lyrics.at(-1), a = last.anchor
  assert.equal(last.value, 'Ziel')
  assert.equal(last.event.id, 'n:melody.64:3')
  assert.equal(last.page, pages.length - 1)
  assert.ok(last.editable && hitObject(index, last.page, a.left + a.width / 2, a.top + a.height / 2, 1040, 1471)?.mark === last)
})
