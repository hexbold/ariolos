'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { arrangeStreams } = require('../ensemble-streams.cjs')
const { starter, templates } = require('../operations.cjs')
const { editBarBlock } = require('../append-bar.cjs')
const { editScore, parse, listEvents } = require('../edit.cjs')
const { check, playback, engrave, inspect } = require('../engine.cjs')
const { parseMidi } = require('../renderer/player-midi.js')

const flute = { id: 'flutePart', clef: 'treble' }
const drum = { id: 'kitPart', drums: true }
const upper = { id: 'upper' }, lower = { id: 'lower' }
const bass = { id: 'newBass', clef: 'bass_8' }
const scoreAt = text => text.indexOf('\\score {')
const beforeScore = text => text.slice(0, scoreAt(text))
const scoreOf = text => text.slice(scoreAt(text))
const piano = () => starter('Piano 🎼', 'piano')

// The parent operation has already changed the layout, but --slices must
// still see the valid score before adding or dropping stream references.
async function arrange(original, order, layout) {
  const parsed = await parse(original)
  const newline = original.includes('\r\n') ? '\r\n' : '\n'
  if (!layout) {
    const staves = order.map(({ id, drums }) => {
      const percussion = drums || parsed.model.measures[0].bars[id]?.mode === 'drum'
      const kind = percussion ? 'DrumStaff' : 'Staff'
      const sound = percussion ? '' : ' midiInstrument = "flute"'
      return '    \\new ' + kind + ' \\with { instrumentName = "' + id +
        '" shortInstrumentName = "' + id + '"' + sound + ' } \\' + id
    })
    layout = ['\\score {', '  <<', ...staves, '  >>', '  \\layout {}', '  \\midi {}', '}', ''].join(newline)
  }
  const source = beforeScore(original) + layout
  const next = await arrangeStreams({ original, source, ...parsed }, order)
  assert.equal(scoreOf(next), layout)
  return next
}

async function verify(source, order) {
  const [status, { model }, { pages }, info] = await Promise.all([
    check(source), parse(source), engrave(source), inspect(source),
  ])
  assert.deepEqual(status.errors, [])
  const ids = order.map(s => s.id)
  assert.deepEqual(model.streams, ids)
  assert.deepEqual(info.parts.flatMap(p => p.streams), ids)
  assert.deepEqual(model.tail.filter(n => n.value?.type === 'seq').map(n => n.name), ids)
  const refs = [...source.matchAll(/^([A-Za-z]+)\.(\d+) = /gm)].map(match => match[1] + '.' + match[2])
  assert.deepEqual(refs, model.measures.flatMap(m => ids.map(id => id + '.' + m.label)))
  return pages
}

test('all Studio templates add pitched and percussion staves in every measure and round trip exactly', async () => {
  for (const template of templates) {
    const source = await starter('Ensemble 🎹', template)
    const { model } = await parse(source)
    const old = model.streams.map(id => ({ id }))
    const order = [flute, ...old, drum]
    const expanded = await arrange(source, order)
    const pages = await verify(expanded, order)
    const anchors = pages.flatMap(p => p.anchors)
    for (const measure of model.measures) {
      for (const { id } of [flute, drum]) {
        assert.ok(anchors.some(a => a.a === 'n:' + id + '.' + measure.label + ':0' && a.role === 'rest'))
      }
    }
    assert.match(expanded, /flutePart = \{\n  \\clef treble \\key c \\major \\time 4\/4 \\tempo/)
    assert.match(expanded, /kitPart = \{\n  \\time 4\/4\n/)
    assert.equal(await arrange(expanded, old, scoreOf(source)), source)
  }
})

test('moving an intact piano above the flute retains both hands, sounding pitches and command ownership', async () => {
  const original = await starter('Etüde', 'example')
  const pianoBlock = scoreOf(original).split('\\score {\n')[1].split('  \\layout')[0]
  const line = '  \\new Staff \\with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } \\flutePart\n'
  const block = before => '\\score {\n  <<\n' + (before ? line + pianoBlock : pianoBlock + line) +
    '  >>\n  \\layout {}\n  \\midi {}\n}\n'
  const first = await arrange(original, [flute, upper, lower], block(true))
  const order = [upper, lower, flute]
  const moved = await arrange(first, order, block(false))
  await verify(moved, order)
  assert.match(moved, /upper = \{\n  \\clef treble \\key c \\major \\time 4\/4 \\tempo 4 = 92/)
  assert.equal(moved.match(/\\tempo/g).length, 1)
  const notes = async source => {
    const { midi, bar_map } = await playback(source)
    return parseMidi(midi, bar_map).notes.map(n => [n.key, n.time, n.end])
  }
  assert.deepEqual(await notes(moved), await notes(original))
  assert.equal(await arrange(moved, [upper, lower], scoreOf(original)), original)
  await assert.rejects(arrange(moved, [flute]), /unmarked rests/)
})

async function fourBars() {
  return (await editBarBlock(await piano(), { action: 'bars', operation: 'append', count: 3 })).source
}
async function set(source, action, bar, fields) {
  return (await editScore(source, { stream: 'upper', index: 0, bar, action, ...fields })).source
}

test('a dotted pickup, grouped and scaled meters, key changes, labels and barlines follow a new top drum staff', async () => {
  let source = await fourBars()
  source = await set(source, 'meterChange', '2', { meter: '7/8', groups: [2, 2, 3] })
  source = await set(source, 'meterChange', '4', { meter: '5/4' })
  source = await set(source, 'keyChange', '2', { key: 'ef', mode: 'minor' })
  const label = 'A 🎶 "%"} \\upper.2 |'
  source = await set(source, 'tempo', '2', { bpm: 115, unit: '4.', label })
  source = await set(source, 'rehearsal', '2', { value: 'Refrain' })
  source = await set(source, 'rehearsal', '1', { value: '', automatic: true })
  source = await set(source, 'pickup', '1', { value: '8.' })
  source = await set(source, 'barline', '3', { value: '||' })
  source = source.replace('lower.4 = { R1*5/4 }', 'lower.4 = { g1 g4 }')
  const order = [drum, bass, upper, lower]
  const added = await arrange(source, order)
  const pages = await verify(added, order)
  assert.ok(pages.some(p => p.svg.includes('data-a="m:2/mark" aria-label="Refrain"')))
  assert.match(added, /newBass = \{\n  \\clef "bass_8" \\key c \\major/)
  for (const [i, rest] of ['r8.', 'R1', 'R2..', 'R2..', 'R1*5/4'].entries()) {
    assert.ok(added.includes('kitPart.' + i + ' = \\drummode { ' + rest + ' }'))
    assert.ok(added.includes('newBass.' + i + ' = { ' + rest + ' }'))
  }
  assert.equal(added.match(/\\bar "\|\|"/g).length, 4)
  assert.equal(added.match(/\\time 2,2,3 7\/8/g).length, 4)
  assert.equal(added.match(/\\key ef \\minor/g).length, 3)
  const moved = await arrange(added, [lower, flute, bass])
  await verify(moved, [lower, flute, bass])
  assert.equal(moved.match(/\\key ef \\minor/g).length, 3)
  const expected = (await playback(source)).bar_map.bars
  for (const next of [added, moved]) {
    const rows = await listEvents(next)
    assert.equal(rows[0].pickup.duration, '8.')
    assert.deepEqual(rows.find(e => e.bar === '1').rehearsal, { value: '', automatic: true })
    assert.equal(rows.find(e => e.bar === '2').tempo.label, label)
    assert.deepEqual((await playback(next)).bar_map.bars, expected)
  }
})

test('repeat wrappers, tempo and rehearsal locations agree on both passes and in both endings', async () => {
  let source = await fourBars()
  source = await set(source, 'repeat', '1', { end: '4', count: 2, endings: ['3', '4'] })
  source = await set(source, 'tempo', '3', { bpm: 120, unit: '4.', label: 'Vivo' })
  source = await set(source, 'rehearsal', '4', { value: 'Coda' })
  source = source.replace('lower.4 = { R1 }', 'lower.4 = { c1 }')
  const order = [flute, lower, drum]
  const next = await arrange(source, order)
  await verify(next, order)
  assert.equal(next.match(/\\repeat volta 2/g).length, 3)
  assert.match(next, /\\tempo 4 = 96\s+\\repeat volta 2/)
  assert.match(next, /\\alternative \{ \{ \\tempo "Vivo" 4\. = 120 \\flutePart\.3 \| \} \{ \\sectionLabel "Coda" \\flutePart\.4/)
  const played = (await playback(next)).bar_map.bars
  assert.deepEqual(played.map(b => b.n), [1, 2, 3, 1, 2, 4])
  assert.deepEqual(played, (await playback(source)).bar_map.bars)
})

test('a percussion-only score can regain a pitched staff without giving the drums a key', async () => {
  const alone = await arrange(await piano(), [drum])
  await verify(alone, [drum])
  assert.ok(!alone.includes('\\key') && !alone.includes('\\clef'))
  const next = await arrange(alone, [bass, drum])
  await verify(next, [bass, drum])
  assert.match(next, /\\clef "bass_8" \\key c \\major \\time 4\/4 \\tempo 4 = 96/)
  assert.equal(next.match(/\\key/g).length, 1)
  assert.equal(await arrange(next, [drum]), alone)
})

test('CRLF, Unicode and literal comments survive reordering, deletion and no-op edits exactly once', async () => {
  const source = (await piano()).replace('upper.1 =', '% 🎵 hi\nupper.1 =')
    .replace('\nlower.1', ' % tail 🎵\n% lower\nlower.1')
    .replace('upper = {', '% for upper\nupper = {')
    .replace('\\upper.1 |', '% \\upper.1 | \\tempo 2 = 42 }\n  \\upper.1 |')
    .replace('lower = {', 'lower = { % keep')
    .replaceAll('\n', '\r\n')
  const changedScore = source.replace('"Piano"', '"Fortepiano"')
  assert.equal(await arrangeStreams({ original: source, source: changedScore, ...await parse(source) },
    [upper, lower]), changedScore)
  const moved = await arrange(source, [lower, upper, flute])
  await verify(moved, [lower, upper, flute])
  assert.match(moved, /% lower\r\nlower\.1 = \{ R1 \}\r\n% 🎵 hi\r\nupper\.1 = \{ R1 \} % tail 🎵/)
  assert.match(moved, /% for upper\r\nupper = \{/)
  const cut = await arrange(moved, [lower, flute])
  await verify(cut, [lower, flute])
  const comments = s => s.match(/%[^\r\n]*/g).sort()
  for (const text of [moved, cut]) {
    assert.doesNotMatch(text, /(?<!\r)\n/)
    assert.deepEqual(comments(text), comments(source))
  }
})

test('reject sounding notes, attached signs, spacers, detached directives and malformed orders', async () => {
  const source = await piano()
  for (const body of ["c'1", 'r4\\f r2.', 'R1^"solo"', 's1', '<< { r1 } \\\\ { c1 } >>']) {
    await assert.rejects(arrange(source.replace('upper.1 = { R1 }', 'upper.1 = { ' + body + ' }'), [lower]),
      { code: 'unsupported_edit' })
  }
  const annotated = source.replace('upper.1 =', '%@source keep\nupper.1 =')
  await assert.rejects(arrange(annotated, [lower]), { code: 'unsupported_edit' })
  const extra = source.replace('\\lower.1 |', '\\mark \\default \\lower.1 |')
  await assert.rejects(arrange(extra, [upper]), { code: 'unsupported_edit' })
  const changed = source.replace('lower.1 = { R1 }', 'lower.1 = { c1 }')
  await assert.rejects(arrangeStreams({ source: changed, original: source, ...await parse(source) }, [upper]),
    { code: 'unsupported_edit' })
  const snapshot = { source, ...await parse(source) }
  for (const order of [[], [upper, upper], [null], [upper, { id: 'flute.1', clef: 'treble' }],
    [{ id: 'flute', clef: 'treble \\tempo 4=92' }], [{ id: 'drums', drums: 'yes' }], [{ id: 'x' }]]) {
    await assert.rejects(arrangeStreams(snapshot, order), { code: 'invalid_edit' })
  }
})
