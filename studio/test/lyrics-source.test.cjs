'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { parse, editScore, listEvents } = require('../edit.cjs')
const { engrave } = require('../engine.cjs')
const { lyricMap } = require('../lyrics.cjs')
const { emptyScore } = require('../templates.cjs')

function song(lyrics, music = "c'8 d'8 e'8 f'8 g'8 a'8 b'8 c''8") {
  const staff = '  \\new Staff \\with { midiInstrument = "acoustic grand" } \\melody'
  return emptyScore('empty', 'Lied 🎵')
    .replace('melody.1 = { R1 }', 'melody.1 = { ' + music + ' }')
    .replace('melody = {', '% 🎵 verseOne = \\lyricmode { "wie schön" -- heit }\n' +
      'verseOne = \\lyricmode { ' + lyrics + ' }\n\nmelody = {')
    .replace(staff, ['  <<', '  ' + staff.replace('\\melody', '<< \\new Voice = "song" \\melody >>'),
      '    \\new Lyrics \\lyricsto "song" \\verseOne', '  >>'].join('\n'))
    .replaceAll('\n', '\r\n')
}

const literal = (source, span) => span && source.slice(span.start, span.end)
async function anchors(source) {
  const layout = await engrave(source)
  return new Set(layout.pages.flatMap(p => p.anchors.filter(a => a.role === 'lyric').map(a => a.a)))
}

test('verse spans isolate original quoted tokens and explicit connectors in UTF-16, excluding comments and CRLF', async () => {
  const source = song('\\set stanza = "1." "wie schön"   --  heit % 🎶 "wie schön" -- heit\n' +
    '    "non-stop"   __ _ "zwei Worte"   Lü~ge  schön')
  const context = { source, ...await parse(source) }
  const staff = lyricMap(context, { sourceSpans: true }).get('melody')
  const { items } = staff.verses[0]
  const first = source.indexOf('"wie schön"', source.indexOf('\\set stanza'))
  assert.deepEqual(items[0].sourceSpan, { start: first, end: first + '"wie schön"'.length })
  assert.deepEqual(items.map(item => literal(source, item.sourceSpan)),
    ['"wie schön"', 'heit', '"non-stop"', undefined, '"zwei Worte"', 'Lü~ge', 'schön', undefined])
  assert.equal(literal(source, items[0].hyphenSpan), '--')
  assert.equal(literal(source, items[2].extenderSpan), '__')
  assert.equal(source.slice(items[0].sourceSpan.end, items[0].hyphenSpan.start), '   ')
  assert.equal(source.slice(items[1].sourceSpan.end, items[2].sourceSpan.start), ' % 🎶 "wie schön" -- heit\r\n    ')
  assert.equal(source.slice(items[2].sourceSpan.end, items[2].extenderSpan.start), '   ')
  assert.deepEqual(items[3], { value: '' }) // explicit _
  assert.deepEqual(items[7], { value: '' }) // unfilled final slot
  assert.equal(items[4].anchor, 'l:0:3')
  const printed = await anchors(source)
  for (const item of items) if (item.sourceSpan) assert.ok(printed.has(item.anchor))
  assert.ok(printed.has(items[0].anchor + '/hyphen'))
  assert.ok(printed.has(items[2].anchor + '/extender'))
  assert.ok(printed.has(items[0].anchor + '/stanza'))
  const normal = lyricMap(context).get('melody')
  assert.deepEqual(normal, lyricMap(context, { sourceSpans: false }).get('melody'))
  assert.deepEqual(normal.verses[0].items, items.map(({ sourceSpan, hyphenSpan, extenderSpan, ...item }) => item))
})

test('quoted literal underscores and hyphens are words, unquoted skips have no source destination', async () => {
  const source = song('"_" "__" "--" _ La _ _ _')
  const { items } = lyricMap({ source, ...await parse(source) }, { sourceSpans: true }).get('melody').verses[0]
  assert.deepEqual(items.map(item => literal(source, item.sourceSpan)),
    ['"_"', '"__"', '"--"', undefined, 'La', undefined, undefined, undefined])
  assert.ok(items.every(item => !item.hyphenSpan && !item.extenderSpan))
  assert.deepEqual(await anchors(source), new Set(items.flatMap(item => item.sourceSpan ? [item.anchor] : [])))
})

test('repeated words in multiple verses, staff groups and piano resolve by declaration, anchors by layout order', async () => {
  let source = emptyScore('jazz', 'Chor 🎵')
    .replace(/^(trumpetPart|tenorSax|upper)\.1 = \{ R1 \}$/gm, "$1.1 = { c'4 d'4 e'4 f'4 }")
    .replaceAll('\n', '\r\n')
  for (const [stream, verse, text] of [
    ['tenorSax', 1, 'La-la _ Jetzt'], ['tenorSax', 2, 'Ah __ _ du dort'],
    ['trumpetPart', 1, 'La-la _ Jetzt'], ['upper', 1, 'La-la _ Jetzt'],
  ]) {
    source = (await editScore(source, { action: 'lyrics', stream, verse, text, bar: '1', index: 0 })).source
  }
  const map = lyricMap({ source, ...await parse(source) }, { sourceSpans: true })
  const printed = await anchors(source)
  assert.deepEqual(map.get('drumPart').verses, [])
  for (const [stream, verse, name, order] of [
    ['trumpetPart', 1, 'verseThree', 0], ['tenorSax', 1, 'verseOne', 1],
    ['tenorSax', 2, 'verseTwo', 2], ['upper', 1, 'verseFour', 3],
  ]) {
    const data = map.get(stream).verses[verse - 1]
    assert.equal(data.name, name)
    const first = data.items[0], header = name + ' = \\lyricmode { '
    assert.equal(first.sourceSpan.start, source.indexOf(header) + header.length)
    assert.equal(literal(source, first.sourceSpan), verse === 2 ? 'Ah' : 'La')
    assert.equal(first.anchor, 'l:' + order + ':0')
    assert.ok(printed.has(first.anchor))
    const type = verse === 2 ? 'extender' : 'hyphen'
    assert.ok(printed.has(first.anchor + '/' + type))
    assert.equal(literal(source, first[type + 'Span']), verse === 2 ? '__' : '--')
  }
})

test('event navigation attaches each source word to its sung onset across grace, tie and tuplet groups', async () => {
  const source = song('La __ so _ "dein Herz" geht', "\\grace { d'16 } e'4~ e'4 \\tuplet 3/2 { f'8 g'8 a'8 } b'4")
  const events = await listEvents(source, { sourceSpans: true })
  const words = events.flatMap(e => (e.sourceSpan.lyrics || []).map(row =>
    [e.index, row.slot, literal(source, row.word), literal(source, row.extender)]))
  assert.deepEqual(words, [[0, 0, 'La', '__'], [2, 1, 'so', undefined],
    [4, 3, '"dein Herz"', undefined], [5, 4, 'geht', undefined]])
  assert.deepEqual(events[0].lyrics, (await listEvents(source))[0].lyrics)
})
