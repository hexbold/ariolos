'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { withEngine, parseJSON } = require('../engine-process.cjs')
const { engrave } = require('../engine.cjs')
const { emptyScore } = require('../templates.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { articulations, articulationToken, readArticulation, toggleArticulations } = require('../expressions.cjs')

const score = music => emptyScore('empty', 'Etüde 🎼')
  .replace('{ R1 }', '{ ' + music + ' } % c4-. \\fermata \\trill')

async function render(bars) {
  const source = emptyScore('empty', 'Zeichen 🎻')
    .replace('melody.1 = { R1 }', bars.map((music, i) => 'melody.' + (i + 1) + ' = { ' + music + ' }').join('\n'))
    .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
  const { model } = await withEngine(undefined, async ({ run }) =>
    parseJSON(await run(['score', 'parse', '--full'], Buffer.from(source))))
  const { pages } = await engrave(source)
  const lines = source.split('\n')
  const anchors = new Map(pages.flatMap(p => p.anchors).map(a => [a.a, a]))
  function anchor(id, token) {
    const mark = anchors.get('n:melody.' + id)
    assert.ok(mark, id)
    assert.ok(lines[mark.line - 1].startsWith(token, mark.col), id + ' → ' + token)
    return mark
  }
  return { items: model.measures.map(m => m.bars.melody.items), anchor }
}

test('all 41 spellings and direction prefixes agree with native names, source positions and placement', async () => {
  const signs = [...articulations]
  assert.equal(signs.length, 41)
  assert.deepEqual(signs.slice(0, 7).map(([, sign]) => sign), ['-.', '->', '--', '-^', '-!', '-_', '-+'])
  const prefixes = ['', '^', '_', '-']
  const bars = signs.map(([, value]) => prefixes.map(p => "c'4" + articulationToken(value, p)).join(' '))
  const { items, anchor } = await render(bars)
  for (const [i, [name, value]] of signs.entries()) {
    const positions = prefixes.map((p, j) => {
      const expected = value[0] === '-' ? (p || '-') + value[1] : p + '\\' + name
      const [mark] = items[i][j].post
      assert.equal(mark.kind, 'articulation')
      assert.equal(mark.name, name)
      assert.equal(mark.dir, [undefined, 'up', 'down', undefined][j])
      assert.equal(readArticulation('x' + expected, 1, mark), expected)
      const glyph = anchor((i + 1) + ':' + j + '/m0', expected)
      assert.equal(glyph.role, 'articulation')
      return glyph.top
    })
    assert.ok(positions[1] < positions[2], name)
  }
})

test('all seven short signs can also be read as directed names without normalizing the source', async () => {
  const names = [...articulations.keys()].slice(0, 7)
  const forms = names.map(name => ['-', '^', '_'].map(p => p + '\\' + name))
  const { items, anchor } = await render(forms.map(signs => signs.map(s => "c'4" + s).join(' ') + ' r4'))
  for (const [i, signs] of forms.entries()) {
    for (const [j, sign] of signs.entries()) {
      const [mark] = items[i][j].post
      assert.equal(mark.name, names[i])
      assert.equal(readArticulation(sign, 0, mark), sign)
      assert.equal(anchor((i + 1) + ':' + j + '/m0', sign).role, 'articulation')
    }
    assert.equal(readArticulation('\\' + names[i], 0, items[i][0].post[0]), '\\' + names[i])
  }
})

test('chord fingerings occupy the first slots, ties and beams have no /m slot, commands remain distinct', async () => {
  const { items: [bar], anchor } = await render([
    "<c'-1~ e'-3 g'>8[-5\\p-.^\\fermata _\\upbow <c' f'>8]\\breathe c'4(\\startTrillSpan\\mordent d'4)\\stopTrillSpan e'4\\caesura",
  ])
  for (const [n, sign] of ['-1', '-3', '-5', '\\p', '-.', '^\\fermata', '_\\upbow'].entries()) {
    const a = anchor('1:0/m' + n, sign)
    assert.equal(a.role, n === 3 ? 'dynamic' : 'articulation')
    if (n >= 4) assert.equal(readArticulation(sign, 0, bar[0].post[n - 1]), sign)
  }
  assert.equal(anchor('1:0/t0', '~').role, 'tie')
  assert.equal(anchor('1:2/m2', '\\mordent').role, 'articulation')
  for (const [id, command] of [['1:1/m0', bar[2]], ['1:2/m1', bar[3].post[1]], ['1:4/m0', bar[6]]]) {
    const sign = '\\' + command.name
    assert.equal(anchor(id, sign).role, 'articulation')
    assert.equal(readArticulation(sign, 0, command), undefined)
  }
})

test('preserve spaces in existing signs and protect command boundaries in compact scores', async () => {
  const spaced = ['^ \\trill', '- \\fermata', '_\t\\upbow', '- .']
  const { items } = await render([
    spaced.map(s => "c'4" + s).join(' '),
    "c'4" + articulationToken('\\fermata', '^', '_2') + "_2 d'4" + articulationToken('\\trill', '', '-_') +
      "-_ e'4" + articulationToken('\\turn', '_', "f'") + "f'4",
  ])
  for (const [i, sign] of spaced.entries()) assert.equal(readArticulation(sign, 0, items[0][i].post[0]), sign)
  assert.deepEqual(items[1].map(n => n.post?.map(m => m.name ?? m.value)), [
    ['fermata', 2], ['trill', 'portato'], ['turn'], undefined,
  ])
  assert.equal(articulationToken('\\turn', '', '\\p'), '\\turn')
  assert.equal(articulationToken('-.', '_', "d'"), '_.')
})

test('edit and move one directed ornament while preserving adjacent marks, comments and compact notes', async () => {
  const at = { stream: 'melody', bar: '1', index: 0 }
  const edit = async (source, change) => {
    const result = await editScore(source, { ...at, action: 'articulation', ...change })
    await engrave(result.source)
    return result.source
  }
  const original = score("c'4-1^._\\upbow\\p d'4e'4f'4")
  await engrave(original)
  const changed = await edit(original, { markIndex: 1, value: '\\trill' })
  assert.equal(changed, score("c'4-1^\\trill _\\upbow\\p d'4e'4f'4"))
  assert.deepEqual((await listEvents(changed))[0].postMarks.map(m => m.value), ['1', '\\trill', '\\upbow', 'p'])
  const moved = await edit(changed, { markIndex: 2, to: { ...at, index: 1 } })
  assert.equal(moved, score("c'4-1^\\trill \\p d'4_\\upbow e'4f'4"))
  const short = await edit(moved, { markIndex: 1, value: '->' })
  assert.equal(short, score("c'4-1^> \\p d'4_\\upbow e'4f'4"))
  const deleted = await edit(short, { index: 1, value: '' })
  assert.equal(deleted, score("c'4-1^> \\p d'4 e'4f'4"))
  const added = await edit(deleted, { index: 2, value: '\\fermata' })
  assert.equal(added, score("c'4-1^> \\p d'4 e'4\\fermata f'4"))
})

test('unknown commands, guessed prefixes and partial names cannot select an articulation', () => {
  for (const value of ['\\staccato', 'fermata', '\\startTrillSpan', '\\harmonic', '\\turn\\p', '', null])
    assert.throws(() => articulationToken(value), { code: 'invalid_edit' })
  assert.throws(() => articulationToken('\\turn', '\\p'), { code: 'invalid_edit' })
  const mark = { kind: 'articulation', name: 'prall' }
  assert.equal(readArticulation('\\prallmordent', 0, mark), undefined)
  assert.equal(readArticulation('_\\prall', 0, { ...mark, dir: 'up' }), undefined)
  assert.equal(readArticulation('\\prall', 0, { ...mark, dir: 'down' }), undefined)
  assert.equal(readArticulation('-\\prall', 0, { ...mark, dir: 'sideways' }), undefined)
})

const range = (source, value, first, last, bar = '1') => editScore(source, {
  action: 'range', operation: 'articulation', value, stream: 'melody',
  bar: '1', index: first, end: { bar, index: last },
})

test('a mixed phrase gains missing marks, then loses only the chosen marks on its notes across both bars', async () => {
  const phrase = (chord, d, e, c2, d2) =>
    score("<c'-1 e'-3 g'-5>4" + chord + "\\p^\"dolce\" r4-. d'4" + d + "_>\\f e'4" + e + "^\\upbow")
      .replace('melody = {', "melody.2 = { c'4" + c2 + " d'4" + d2 + " e'2-. }\nmelody = {")
      .replace('\\melody.1 |', '\\melody.1 | \\melody.2 |').replaceAll('\n', '\r\n')
  const before = phrase('^\\staccato', '', '', '-.', '^.')
  const filled = await range(before, '-.', 0, 1, '2')
  assert.equal(filled.source, phrase('^\\staccato', '-.', '-.', '-.', '^.'))
  await engrave(filled.source)
  const cleared = await range(filled.source, '-.', 0, 1, '2')
  assert.equal(cleared.source, phrase('', '', '', '', ''))
  await engrave(cleared.source)
})

test('toggle a named sign on one note, distinguishing trill signs from trill spans and protecting command boundaries', async () => {
  const source = score("c4\\trill-._1d4 e2")
  const removed = await range(source, '-.', 0, 0)
  assert.equal(removed.source, score("c4\\trill _1d4 e2"))
  await engrave(removed.source)
  const inserted = await range(score('c4_1d4 e2'), '\\fermata', 0, 0)
  assert.equal(inserted.source, score('c4\\fermata _1d4 e2'))
  await engrave(inserted.source)
  const trill = score("c4\\startTrillSpan\\trill d4\\stopTrillSpan e2")
  const result = await range(trill, '\\trill', 0, 0)
  assert.equal(result.source, score("c4\\startTrillSpan d4\\stopTrillSpan e2"))
  await engrave(result.source)
})

test('range articulation respects second-voice indices, tuplet membership and beam brackets', async () => {
  const voice = notes => score("<< { <c' e'>1 } \\\\ { \\tuplet 3/2 { " + notes + ' } f2. } >>')
  const source = voice('c8[ d8 e8]')
  const result = await range(source, '\\downbow', 1, 3)
  assert.equal(result.source, voice('c8\\downbow[ d8\\downbow e8\\downbow]'))
  assert.equal(result.focus.index, 1)
  await engrave(result.source)
  assert.equal((await range(result.source, '\\downbow', 1, 3)).source, source)
})

test('empty, rest-only, invalid and ambiguous ranges are refused before any partial edit', async () => {
  assert.throws(() => toggleArticulations({ selected: [], value: '-.' }), { code: 'invalid_edit' })
  await assert.rejects(range(score('r4-. r4\\fermata r2'), '-.', 0, 2), { code: 'invalid_edit' })
  for (const value of ['', undefined, 'fermata', '\\staccato', '\\trill\\p', '^.', 1])
    await assert.rejects(range(score('c1'), value, 0, 0), { code: 'invalid_edit' })
  for (const [value, notes] of [['-.', 'c4 d4-.^. e2'], ['\\fermata', 'c4 d4^\\fermata _\\fermata e2']])
    await assert.rejects(range(score(notes), value, 0, 2), { code: 'unsupported_edit' })
})

test('the palette uses a native, standalone glyph for each selectable sign', async () => {
  const signs = await require('../marking-preview.cjs').markingPreviews()
  assert.deepEqual(Object.keys(signs).sort(), [...articulations.values()].sort())
  for (const svg of Object.values(signs))
    assert.match(svg, /^<svg xmlns="http:\/\/www.w3.org\/2000\/svg" viewBox="[-\d. e+]+"><path d="[MLCZ\d. -]+"\/><\/svg>$/)
})

test('an isolated rest can carry a fermata, including a full bar rest', async () => {
  for (const music of ['r2 c2', 'R1']) {
    const source = score(music)
    const result = await range(source, '\\fermata', 0, 0)
    assert.equal(result.source, source.replace(music + ' }', music.replace(/^(.2|R1)/, '$1\\fermata') + ' }'))
    await engrave(result.source)
    assert.equal((await range(result.source, '\\fermata', 0, 0)).source, source)
  }
})
