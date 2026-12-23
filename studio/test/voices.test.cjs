'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { withEngine, parseJSON } = require('../engine-process.cjs')
const { engrave, playback } = require('../engine.cjs')
const { voicesInBar, editVoices } = require('../voices.cjs')

const simultaneous = (...rows) => '<< ' + rows.map(row => '{ ' + row + ' }').join(' \\\\ ') + ' >>'
const piano = music => emptyScore('piano', 'Etüde 🎼').replace('R1', music)
const change = { action: 'addVoice', bar: '1', stream: 'upper', index: 0 }

// Map the parser's code point offsets to JS string indices here, with
// source columns for comparison to the native glyph anchors.
async function parse(source) {
  const { model, positions } = await withEngine(undefined, async ({ run }) =>
    parseJSON(await run(['score', 'parse', '--full'], Buffer.from(source))))
  const chars = Array.from(source)
  const locations = new Map(positions.map(([path, offset]) => {
    const prefix = chars.slice(0, offset)
    const lines = prefix.join('').split('\n')
    return [path, { at: lines.join('\n').length, line: lines.length, col: offset - prefix.lastIndexOf('\n') - 1 }]
  }))
  return {
    voices: (i = 0, stream = 'upper') => voicesInBar(model, locations, i, stream),
    edit: (params = {}, i = 0) => editVoices(source, model, locations, i, { ...change, ...params }),
    model, locations,
  }
}

test('two to four local voices round trip without disturbing the other staff, comments or formatting', async () => {
  const music = "<c' e'>4-1\\p g'8 a'8 b'2^\"dolce { } 100%\""
  const original = piano(music)
    .replace('upper.1 = { ', '% upper.1 = { R1 }\n  upper.1  = {   ')
    .replace('\nlower.1', ' % 🎵 \\upper.1 | }\nlower.1')
    .replaceAll('\n', '\r\n')
  const sources = [original]
  for (let count = 2; count <= 4; count++) {
    const { source, focus } = (await parse(sources.at(-1))).edit({ index: 0 })
    assert.deepEqual(focus, { stream: 'upper', bar: '1', index: count + 2, head: 0 })
    assert.equal(source, original.replace('{   ' + music + ' }',
      '{ << {   ' + music + ' }' + ' \\\\ { r1 }'.repeat(count - 1) + ' >> }'))
    const rows = (await parse(source)).voices()
    assert.equal(rows.length, count)
    assert.equal(rows.at(-1).offset, focus.index)
    assert.equal(rows.at(-1).count, 1)
    const layout = await engrave(source)
    assert.ok(layout.pages[0].anchors.some(a => a.a === 'n:upper.1:' + focus.index && a.role === 'rest'))
    assert.equal((await playback(source)).bar_map.bars.length, 1)
    sources.push(source)
  }
  assert.throws((await parse(sources.at(-1))).edit, /at most four/)
  for (let count = 4; count >= 2; count--) {
    const { source, focus } = (await parse(sources.pop())).edit({ action: 'removeVoice', voice: count })
    assert.deepEqual(focus, { stream: 'upper', bar: '1', index: 0, head: 0 })
    assert.equal(source, sources.at(-1))
  }
})

test('branch-local event, chord and spacer offsets identify the original glyphs even at a unison', async () => {
  const source = piano(simultaneous("c'4 d'4 <e' g'>2", "c'4 s4 <g' b'>2", 'r1'))
  const { voices, locations } = await parse(source)
  const rows = voices()
  assert.deepEqual(rows.map(({ voice, offset, count }) => [voice, offset, count]), [[1, 0, 3], [2, 3, 3], [3, 6, 1]])
  const prefix = '/measures/0/bars/upper/items/'
  const anchors = (await engrave(source)).pages[0].anchors
  assert.ok(!anchors.some(a => a.a.startsWith('n:upper.1:4')))
  for (const [v, row] of rows.entries()) {
    const items = row.measure.bars.upper.items
    for (const [j, item] of items.entries()) {
      const local = prefix + j, original = prefix + '0/items/' + 2 * v + '/items/' + j
      assert.equal(row.locations.get(local), locations.get(original))
      if (item.type === 'skip') continue
      for (let h = 0; h < (item.notes?.length || 1); h++) {
        const id = 'n:upper.1:' + (row.offset + j) + (item.type === 'rest' ? '' : '/h' + h)
        const anchor = anchors.find(a => a.a === id)
        const leaf = row.locations.get(local + (item.notes ? '/notes/' + h : ''))
        assert.deepEqual([leaf.line, leaf.col], [anchor.line, anchor.col])
      }
    }
  }
  locations.delete(prefix + '0/items/2/items/2/notes/1')
  assert.equal(voices(), null)
})

test('a tuplet in either voice retains nested leaf addresses, chord heads and performed time', async () => {
  const music = "\\tuplet 3/2 { <d' f'>8 e'8 f'8 } g'2."
  const original = piano(music)
  const added = (await parse(original)).edit({ index: 3 })
  assert.equal(added.source, piano(simultaneous(music, 'r4 r4 r2')))
  assert.equal(added.focus.index, 5)
  assert.equal((await parse(added.source)).edit({ action: 'removeVoice' }).source, original)
  const source = piano(simultaneous(music, music))
  const { voices } = await parse(source)
  const rows = voices()
  const anchors = (await engrave(source)).pages[0].anchors
  for (const [n, row] of rows.entries()) {
    assert.equal(row.count, 4)
    assert.equal(row.offset, n * 4)
    const location = row.locations.get('/measures/0/bars/upper/items/0/items/0/notes/1')
    const anchor = anchors.find(a => a.a === 'n:upper.1:' + row.offset + '/h1')
    assert.ok(source.startsWith("f'>8", location.at))
    assert.equal(location.col, anchor.col)
  }
  const third = (await parse(source)).edit({ index: 6 })
  assert.equal(third.source, piano(simultaneous(music, music, 'r1')))
  assert.equal(third.focus.index, 8)
  await engrave(third.source)
})

test('new voices follow the local meter, pickup and irregular beats without touching the assemblies', async () => {
  const original = emptyScore('empty', 'Study')
    .replace('melody.1 = { R1 }', "melody.0 = { e'4 }\nmelody.1 = { R1 }\nmelody.2 = { c'2. }\nmelody.3 = { d'2 e'8 }")
    .replace('\\melody.1 |', '\\partial 4 \\melody.0 | \\melody.1 | \\time 3/4 \\melody.2 | \\time 5/8 \\melody.3 |')
  const fixture = await parse(original)
  for (const [i, [music, rest]] of [["e'4", 'r4'], ['R1', 'r1'], ["c'2.", 'r2.'], ["d'2 e'8", 'r2 r8']].entries()) {
    const target = { stream: 'melody', bar: String(i) }
    const { source } = fixture.edit(target, i)
    assert.equal(source, original.replace('{ ' + music + ' }', '{ ' + simultaneous(music, rest) + ' }'))
    await engrave(source)
    const back = (await parse(source)).edit({ ...target, action: 'removeVoice' }, i)
    assert.equal(back.source, original)
  }
})

test('only plain silent final voices can be removed, never notes, inner branches or markings', async () => {
  for (const tail of ['r1', 'R1', 'r2 r2', 's1']) {
    const { edit } = await parse(piano(simultaneous("c'1", tail)))
    assert.equal(edit({ action: 'removeVoice' }).source, piano("c'1"))
  }
  for (const tail of ["g'1", 'r1\\p', 'r1^"wait"', 'r2 s4 r4\\fermata', '\\tuplet 3/2 { r8 r8 r8 } r2.']) {
    const { edit } = await parse(piano(simultaneous("c'1", tail)))
    assert.throws(() => edit({ action: 'removeVoice', voice: 2 }), { code: 'unsupported_edit' })
  }
  const { edit } = await parse(piano(simultaneous("d'1", 'r1', "g'1")))
  assert.throws(() => edit({ action: 'removeVoice', voice: 2 }), /last voice/)
})

test('refuse partial voices, mixed bars, percussion, staff commands and invalid requests', async () => {
  for (const music of [
    simultaneous("d'1", 'r2'), "d'2 " + simultaneous("e'2", 'r2'),
    "c'2 \\clef bass d2", "\\grace { c'8 } d'1",
  ]) {
    const { edit, voices } = await parse(piano(music))
    assert.equal(voices(), null)
    assert.throws(edit, { code: 'unsupported_edit' })
  }
  const jazz = await parse(emptyScore('jazz', 'Band'))
  assert.throws(() => jazz.edit({ stream: 'drumPart' }), { code: 'unsupported_edit' })
  const { edit, voices } = await parse(piano('R1'))
  assert.equal(voices(), null)
  for (const params of [{ stream: 'other' }, { index: 1 }, { index: -1 }, { bar: '2' }, { action: 'removeBar' }])
    assert.throws(() => edit(params), { code: 'invalid_edit' })
  assert.throws(() => edit({ action: 'removeVoice' }), { code: 'unsupported_edit' })
})
