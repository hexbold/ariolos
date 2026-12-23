'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, inspect, playback } = require('../engine.cjs')
const { withEngine, parseJSON } = require('../engine-process.cjs')
const { listEvents, editScore } = require('../edit.cjs')

const score = (...bars) => emptyScore('empty', 'Lied')
  .replace('melody.1 = { R1 }', '% 🎵 \\lyricmode { Echo } \\new Lyrics \\lyricsto "singer" \\verseOne\n' +
    bars.map((music, i) => 'melody.' + (i + 1) + ' = { ' + music + ' }').join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' ')).replaceAll('\n', '\r\n')
const music = "c'4 d'4 e'4 f'4"
const initial = score(music)
const point = { stream: 'melody', bar: '1', index: 0, head: 0 }
const staff = '  \\new Staff \\with { midiInstrument = "acoustic grand" } \\melody'

function imported(text, original = initial) {
  return original.replace('melody = {', 'stanzaA = \\lyricmode { ' + text + ' }\r\n\r\nmelody = {')
    .replace(staff, ['  <<', '  ' + staff.replace('\\melody', '<< \\new Voice = "song" \\melody >>'),
      '    \\new Lyrics \\lyricsto "song" \\stanzaA', '  >>'].join('\r\n'))
}

async function apply(source, change, address = {}) {
  const result = await editScore(source, { ...point, action: 'lyrics', verse: 1, ...address, ...change })
  assert.deepEqual(result.focus, { ...point, ...address })
  return result.source
}

async function printed(source) {
  const gate = await check(source)
  assert.deepEqual(gate.errors, [])
  assert.ok(!gate.warnings.some(w => w.code === 'lyrics.count'))
  const [layout, summary, events] = await Promise.all([engrave(source), inspect(source), listEvents(source)])
  const { makeIndex } = await import('../renderer/notation.js')
  const index = makeIndex({ ...layout, summary }, events)
  const anchors = layout.pages.flatMap(p => p.anchors.filter(a => a.role === 'lyric'))
  const marks = index.marks.flat().filter(m => m.role === 'lyric')
  const token = id => {
    const a = anchors.find(a => a.a === id)
    assert.ok(a?.width > 0 && a.height > 0, id)
    return a
  }
  return { anchors, marks, token, events, index }
}

test('create two verses, edit both independently and keep the voice when deleting the last verse', async () => {
  const source = initial.replace('\\score {', '\\score {\r\n  % \\new Staff \\melody') + '% end\r\n'
  const first = await apply(source, { text: 'Gu-ten Mor-gen' })
  assert.ok(first.includes('verseOne = \\lyricmode { Gu -- ten Mor -- gen }\r\n'))
  assert.ok(first.includes('\\new Voice = "singer" \\melody'))
  assert.ok(!first.replaceAll('\r\n', '').includes('\n'))
  const second = await apply(first, { verse: 2, text: 'Schö-ne Tö-ne' })
  const page = await printed(second)
  assert.equal(page.events.filter(e => e.lyrics).length, 1)
  assert.deepEqual(page.events.map(e => e.lyricIndex), [0, 1, 2, 3])
  const { verses } = page.events[0].lyrics
  assert.deepEqual(verses.map(v => [v.verse, v.text]), [[1, 'Gu -- ten Mor -- gen'], [2, 'Schö -- ne Tö -- ne']])
  assert.ok(page.token('l:0:0').top < page.token('l:1:0').top)
  page.token('l:0:2/hyphen')
  assert.deepEqual((await playback(second)).midi, (await playback(source)).midi)
  const changed = await apply(second, { value: 'gen!' }, { index: 3 })
  assert.equal(changed, second.replace('Mor -- gen', 'Mor -- gen!'))
  const whole = await apply(changed, { verse: 2, text: 'Hör mich' })
  assert.equal(whole, changed.replace('Schö -- ne Tö -- ne', 'Hör mich _ _'))
  await printed(whole)
  const only = await apply(second, { remove: true })
  assert.ok(only.includes('\\lyricsto "singer" \\verseTwo'))
  const remaining = await printed(only)
  assert.equal(remaining.events[0].lyrics.verses[0].items[0].anchor, 'l:0:0')
  const plain = await apply(only, { remove: true })
  assert.ok(plain.includes('\\new Voice = "singer" \\melody'))
  assert.ok(plain.includes('% 🎵 \\lyricmode { Echo } \\new Lyrics \\lyricsto "singer" \\verseOne'))
  assert.ok(plain.endsWith('% end\r\n'))
  assert.deepEqual((await printed(plain)).anchors, [])
  assert.equal(await apply(plain, { text: 'Gu-ten Mor-gen' }), first)
})

test('underscores consume slots but only printed words take anchors, even with multiple words on one note', async () => {
  const source = await apply(initial, { text: '"mein Herz" __ _ "non-stop" singt' })
  const { token, marks, events } = await printed(source)
  const [verse] = events[0].lyrics.verses
  assert.deepEqual(verse.items, [
    { value: 'mein Herz', extender: true, anchor: 'l:0:0' }, { value: '' },
    { value: 'non-stop', anchor: 'l:0:1' }, { value: 'singt', anchor: 'l:0:2' },
  ])
  token('l:0:0/extender')
  assert.equal(marks.find(m => m.anchor.a === 'l:0:1').event.index, 2)
  const word = await apply(source, { value: 'süß', hyphen: true }, { index: 1 })
  assert.equal(word, source.replace(' __ _ ', ' __ süß -- '))
  assert.equal(await apply(word, { value: '' }, { index: 1 }), source)
  const hyphen = await apply(source, { value: 'mein Herz', hyphen: true })
  assert.equal(hyphen, source.replace(' __ ', ' -- '))
  const restored = await apply(hyphen, { value: 'mein Herz', extender: true })
  assert.equal(restored, source)
  const one = await apply(initial, { value: 'du' }, { index: 2 })
  assert.ok(one.includes('{ _ _ du _ }'))
  const silent = await apply(one, { value: '' }, { index: 2 })
  assert.ok(silent.includes('{ _ _ _ _ }'))
  assert.equal((await printed(silent)).anchors.length, 0)
  assert.equal(await apply(silent, { value: 'du' }, { index: 2 }), one)
})

test('slurs, tied chords and grace groups retain the sung addresses through bar lines and tuplets', async () => {
  const source = score("r4 \\grace { d'8 f'16 } e'4( g'4 a'4", "b'4) <c'~ e'>4 <c' f'>4 g'4",
    "\\tuplet 3/2 { c'8 d'8 e'8 } g'4\\( a'4\\) s4")
  const words = 'La __ so __ mi Gu-ten Tag ei-ja'
  const target = { index: 1, head: 1, bar: '2' }
  const written = await apply(source, { text: words }, target)
  const { events, token, marks } = await printed(written)
  const slots = events.find(e => e.lyrics).lyrics.slots
  assert.deepEqual(slots.map(s => s.bar + ':' + s.index), ['1:1', '2:1', '2:3', '3:0', '3:1', '3:2', '3:3', '3:4'])
  assert.equal(marks.find(m => m.anchor.a === 'l:0:0').event.heads[0].a, 'n:melody.1:3/h0')
  token('l:0:0/extender')
  token('l:0:1/extender')
  assert.equal(await apply(written, { value: 'hört' }, target), written.replace('so __', 'hört __'))
  for (const address of [{ index: 0 }, { index: 2 }, { bar: '2', index: 0 }, { bar: '2', index: 2 }])
    await assert.rejects(apply(written, { value: 'no' }, address), { code: 'invalid_edit' })
})

test('one syllable edit preserves stanza labels, comments, literal spelling, elisions and custom spacing', async () => {
  const input = '\\set stanza = "1." "Hal"   --  lo % 🎶 lo \\lyricmode { Echo }\r\n  che~a   "Zeit"'
  const source = imported(input)
  const original = await printed(source)
  original.token('l:0:0/stanza')
  assert.equal(await apply(source, { value: 'Hal' }), source)
  const result = await apply(source, { value: 'Mär' })
  assert.equal(result, source.replace('"Hal"', 'Mär'))
  const changed = await apply(result, { text: 'Mär-chen "che~a" "noch Zeit"' })
  assert.equal(changed, result.replace('  lo %', '  chen %').replace('"Zeit"', '"noch Zeit"'))
  await printed(changed)
  await assert.rejects(apply(changed, { remove: true }), { code: 'unsupported_edit' })
  const trailing = imported('Eins zwei drei vier').replace('vier }', 'vier } % keep this one')
    .replace('\\stanzaA\r\n', '\\stanzaA % and this\r\n')
  const plain = await apply(trailing, { remove: true })
  assert.ok(plain.includes('% keep this one') && plain.includes('% and this'))
  await printed(plain)
})

test('anchor order follows the named contexts, including separate pitched staves', async () => {
  const duet = initial.replace('melody = {', 'second.1 = { c2 d2 }\r\n\r\nmelody = {')
    .replace('\\score {', 'second = { \\clef bass \\key c \\major \\time 4/4 \\second.1 | \\bar "|." }\r\n\\score {')
    .replace(staff, ['  <<',
      '    \\new Staff \\with { instrumentName = "F" shortInstrumentName = "F" midiInstrument = "flute" } \\melody',
      '    \\new Staff \\with { instrumentName = "V" shortInstrumentName = "V" midiInstrument = "viola" } \\second',
      '  >>'].join('\r\n'))
  const lower = await apply(duet, { text: 'Good night' }, { stream: 'second' })
  const both = await apply(lower, { text: 'La li lo la' })
  const page = await printed(both)
  const word = key => page.marks.find(m => m.anchor.a === key)
  assert.equal(word('l:0:0').event.stream, 'melody')
  assert.equal(word('l:0:0').value, 'La')
  assert.equal(word('l:1:0').event.stream, 'second')
  assert.equal(word('l:1:0').value, 'Good')
  assert.equal(await apply(both, { value: 'day' }, { stream: 'second', index: 1 }), both.replace('Good night', 'Good day'))
  const { model } = await withEngine(undefined, async ({ run }) =>
    parseJSON(await run(['score', 'parse', '--full'], Buffer.from(both))))
  assert.deepEqual(model.tail.filter(n => n.value?.type === 'lyrics').map(n => n.value.items[0].text), ['Good', 'La'])
})

test('a lyric in a staff group protects its own onsets but leaves a silent accompaniment available', async () => {
  const first = emptyScore('jazz', 'Gruppe').replace('tenorSax.1 = { R1 }', "tenorSax.1 = { c'4 r4 d'2 }")
  const line = await apply(first, { text: 'Tag Nacht' }, { stream: 'tenorSax' })
  const input = { action: 'input', bar: '1', index: 0, stream: 'lower', pitch: 'c', duration: '1' }
  const accompaniment = await editScore(line, input)
  assert.equal(accompaniment.source, line.replace('lower.1 = { R1 }', 'lower.1 = { c1 }'))
  await assert.rejects(editScore(line, { ...input, stream: 'tenorSax', index: 1, duration: '4' }), /shift the lyrics/)
  const kit = line.replace('\\drummode { R1 }', '\\drummode { sn1 }')
  await assert.rejects(apply(kit, { text: 'Schlag' }, { stream: 'drumPart' }), { code: 'unsupported_edit' })

  const ref = '\\new Lyrics \\lyricsto "singer" \\verseOne'
  const outside = line.replace('      ' + ref + '\n    >>', '    >>\n    ' + ref)
  assert.notEqual(outside, line)
  for (const unsafe of [outside, line.replace(ref, ref.replace('singer', 'other'))]) {
    assert.ok(!(await listEvents(unsafe)).some(e => e.lyrics))
    await assert.rejects(apply(unsafe, { value: 'Ruf' }, { stream: 'tenorSax' }), { code: 'unsupported_edit' })
    await assert.rejects(editScore(unsafe, input), { code: 'unsupported_edit' })
  }
})

test('do not guess through complex voices, repeated verse references, conflicting connectors or ignoreMelismata', async () => {
  const ref = '    \\new Lyrics \\lyricsto "song" \\stanzaA'
  for (const source of [score("<< { c'1 } \\\\ { b2 a2 } >>"), imported('La la la la').replace(ref, ref + '\r\n' + ref),
    imported('\\set ignoreMelismata = ##t Hör mir zu jetzt'), imported('La -- __ li lo la'),
    imported('zu vie le Wör ter'), imported('La -- -- li lo la')]) {
    assert.ok(!(await listEvents(source)).some(e => e.lyrics))
    await assert.rejects(apply(source, { text: 'Test' }), { code: 'unsupported_edit' })
  }
  const short = imported('Sing')
  const completed = await apply(short, { value: 'mit' }, { index: 2 })
  assert.equal(completed, short.replace('Sing }', 'Sing _ mit _ }'))
  await printed(completed)
})

test('reject invalid or unsafe requests and keep the ordinary editor available for overlong imported text', async () => {
  for (const change of [{ text: 'La' , verse: 2 }, { text: 'La', verse: 9 }, { remove: true },
    { text: 'La', remove: true }, { text: 'La', value: 'la' }, { text: 'eins zwei drei vier fünf' },
    { text: '_ _ _ _' }, { text: '   ' }, { text: 'Gib \nAcht' }, { text: 'Noten \\new Staff' },
    { value: 'x', hyphen: true, extender: true }, { value: 'x', extender: 1 }, { value: '' },
    { value: 'x'.repeat(81) }, { value: '\u202eleer' }, { value: '\\markup' }, { value: '{' }, { value: null }])
    await assert.rejects(apply(initial, change), { code: 'invalid_edit' })
  const bar = Array(128).fill("e'128").join(' ')
  const long = score(bar, bar)
  const near = Array(202).fill('a'.repeat(80)).join(' ')
  assert.ok(near.length < 16384)
  await assert.rejects(apply(long, { text: near }), { code: 'invalid_edit' })
  const importedLong = imported(near, long)
  const events = await listEvents(importedLong)
  assert.equal(events.length, 256)
  assert.ok(!events.some(e => e.lyrics))
  const corrected = await editScore(importedLong, { ...point, action: 'pitch', pitch: "f'" })
  assert.equal(corrected.source, importedLong.replace("e'128", "f'128"))
})
