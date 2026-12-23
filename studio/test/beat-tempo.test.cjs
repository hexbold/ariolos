'use strict'

const { test } = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { playback, engrave, check } = require('../engine.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { projectPart } = require('../ensemble.cjs')
const { Player } = require('../renderer/player.js')
const { parseMidi } = require('../renderer/player-midi.js')

const first = "c'4 d'4 e'4 f'4"
const score = (upper = first, lower = 'c4 d4 e4 f4') => emptyScore('piano', 'Tempo 🎵')
  .replace('upper.1 = { R1 }', 'upper.1 = { ' + upper + ' } % \\tempo 8=125')
  .replace('lower.1 = { R1 }', 'lower.1 = { ' + lower + " }\nupper.2 = { g'4 a'4 b'4 c''4 }\nlower.2 = { g1 }")
  .replace(/\\(upper|lower)\.1 \|/g, '\\$1.1 | \\$1.2 |').replace('4 = 96', '4 = 120')
const point = { stream: 'upper', bar: '1', index: 2 }
const tempo = (source, fields) => editScore(source, { action: 'tempo', atBeat: true, ...point, ...fields })
const lento = { unit: '4', bpm: 60 }
const invalid = { code: 'invalid_edit' }, unsupported = { code: 'unsupported_edit' }
const eventAt = (events, stream, index, bar = '1') => events.find(e => e.stream === stream && e.index === index && e.bar === bar)
const inherited = bpm => ({ bpm, label: '', unit: '4', explicit: false })

async function changes(source) {
  const { midi, bar_map } = await playback(source)
  const { timeline } = parseMidi(midi, bar_map)
  return timeline.tempos.slice(1).map(t => [t.tick, Math.round(60 / t.secondsPerTick / timeline.ppq)])
}

test('a change at beat three affects both staves, the Studio player, and the next bar but not the opening tempo', async () => {
  const original = score()
  const { source, focus } = await tempo(original, { ...lento, label: 'Lento' })
  assert.equal(source, original.replace("e'4", "\\tempo \"Lento\" 4 = 60 e'4"))
  assert.deepEqual(focus, { ...point, head: 0 })
  const events = await listEvents(source)
  assert.equal(events.length, 13)
  assert.equal(events[0].beatTempo, undefined)
  assert.deepEqual(events[1].beatTempo, inherited(120))
  assert.deepEqual(events[2].beatTempo, { ...lento, label: 'Lento', explicit: true, anchor: 'm:1/tempo.0' })
  assert.deepEqual(events[3].beatTempo, inherited(60))
  assert.equal(eventAt(events, 'lower', 2).beatTempo, undefined)
  assert.deepEqual(eventAt(events, 'lower', 3).beatTempo, inherited(60))
  for (const e of events) assert.deepEqual(e.tempo, e.bar === '1' ? { ...inherited(120), explicit: true } : inherited(60))
  const { pages } = await engrave(source)
  assert.match(pages[0].svg, /data-role="tempo" data-a="m:1\/tempo\.0" aria-label="Lento"/)
  assert.match(pages[0].svg, /data-a="n:upper\.1:2\/h0"/)
  const { midi, bar_map } = await playback(source)
  const player = new Player()
  try {
    await player.load(midi, bar_map)
    assert.deepEqual(player.score.notes.map(n => n.time), [0, 0, .5, .5, 1, 1, 2, 2, 3, 3, 4, 5, 6])
    assert.equal(player.seekBar(2), true)
    assert.equal(player.position, 3)
    assert.equal(player.setLoop(1, 1), true)
    assert.equal(player.loop.end, 3)
    assert.equal(player.duration, 7)
  } finally { player.dispose() }
  const update = await tempo(source, { unit: '4.', bpm: 60 })
  assert.equal(update.source, source.replace('"Lento" 4 = 60', '"Lento" 4. = 60'))
  assert.deepEqual(await changes(update.source), [[0, 120], [1920, 90]])
  const bar = await tempo(source, { atBeat: false, stream: 'lower', unit: '4', bpm: 100 })
  assert.equal(bar.source, source.replace('4 = 120', '4 = 100'))
  assert.deepEqual(await changes(bar.source), [[0, 100], [1920, 60]])
  assert.equal((await tempo(update.source, { remove: true })).source, original)
})

test('chronological anchors and MIDI survive reverse staff order, insertion and removal', async () => {
  const original = score(first, 'c8 d8 e4 f4 g4')
  const later = await tempo(original, { stream: 'lower', index: 4, bpm: 75, unit: '4', label: 'Finale' })
  const middle = await tempo(later.source, { ...lento, label: 'Lento' })
  const { source } = await tempo(middle.source, { stream: 'lower', index: 1, bpm: 90, unit: '4', label: 'Ora' })
  assert.deepEqual(await changes(source), [[0, 120], [480, 90], [1920, 60], [2880, 75]])
  const { pages } = await engrave(source)
  const events = await listEvents(source)
  for (const [stream, index, number, name] of [['lower', 1, 0, 'Ora'], ['upper', 2, 1, 'Lento'], ['lower', 4, 2, 'Finale']]) {
    const id = 'm:1/tempo.' + number
    assert.equal(eventAt(events, stream, index).beatTempo.anchor, id)
    assert.ok(pages[0].svg.includes('data-role="tempo" data-a="' + id + '" aria-label="' + name + '"'))
  }
  assert.deepEqual(eventAt(events, 'upper', 1).beatTempo, inherited(90))
  assert.deepEqual(events.at(-1).tempo, inherited(75))
  assert.equal(eventAt(events, 'lower', 3).beatTempo, undefined)
  for (const fields of [lento, { ...lento, bpm: 97 }, { remove: true }])
    await assert.rejects(tempo(source, { ...fields, stream: 'lower', index: 3 }), unsupported)
  const removed = await tempo(source, { remove: true })
  assert.deepEqual(await changes(removed.source), [[0, 120], [480, 90], [2880, 75]])
  assert.equal(eventAt(await listEvents(removed.source), 'lower', 4).beatTempo.anchor, 'm:1/tempo.1')
  assert.equal((await tempo(source, { remove: true, stream: 'lower', index: 1 })).source, middle.source)
})

test('a lower rest can change tempo against simultaneous upper voices, with the original note anchors intact', async () => {
  const original = score("<< { c'2 e'2 } \\\\ { b4 a4 g4 f4 } >>", 'c4 d4 r4 f4')
  const { source } = await tempo(original, { stream: 'lower', ...lento })
  assert.equal(source, original.replace('d4 r4', 'd4 \\tempo 4 = 60 r4'))
  assert.deepEqual(await changes(source), [[0, 120], [1920, 60]])
  const events = await listEvents(source)
  assert.equal(eventAt(events, 'upper', 4).voice, 2)
  assert.equal(eventAt(events, 'upper', 4).onset, 256)
  assert.equal(eventAt(events, 'lower', 2).beatTempo.anchor, 'm:1/tempo.0')
  assert.ok(events.filter(e => e.stream === 'upper' && e.bar === '1').every(e => !e.beatTempo))
  await assert.rejects(tempo(original, { ...lento, index: 3 }), unsupported)
  const input = await editScore(source, { ...point, stream: 'lower', action: 'input', pitch: 'e', duration: '4' })
  assert.equal(input.source, source.replace('60 r4', '60 e4'))
  assert.deepEqual(await changes(input.source), [[0, 120], [1920, 60]])
})

test('source labels, signs, chord focus, compact spelling and comments stay separate from the tempo', async () => {
  const original = score("c'4^\"\\\\tempo 4=48\" d'4\\p <e' g'>4 f'4").replaceAll('\n', '\r\n')
  const label = 'Più "chiaro" 🎵 \\tempo 4=124'
  const { source, focus } = await tempo(original, { ...lento, head: 1, label })
  assert.deepEqual(focus, { ...point, head: 1 })
  assert.equal(source, original.replace("<e'", '\\tempo ' + JSON.stringify(label) + " 4 = 60 <e'"))
  assert.deepEqual((await check(source)).errors, [])
  assert.equal((await listEvents(source))[2].beatTempo.label, label)
  const changed = await editScore(source, { ...focus, action: 'pitch', pitch: "af'" })
  const before = await editScore(changed.source, { ...point, index: 1, action: 'pitch', pitch: "cs'" })
  assert.equal(before.source, source.replace("g'>", "af'>").replace("d'4\\p", "cs'4\\p"))
  assert.deepEqual(await changes(before.source), [[0, 120], [1920, 60]])
  assert.equal((await tempo(source, { remove: true })).source, original)
  const compact = score("c'4 d'4\\p\\tempo  8=120 e'4 f'4")
  assert.equal((await tempo(compact, { remove: true })).source, score("c'4 d'4\\p e'4 f'4"))
})

test('a tempo boundary protects the following free rest and resists insertion at an earlier position', async () => {
  const { source } = await tempo(score("c'4 r4 r4 f'4"), lento)
  const events = await listEvents(source)
  assert.equal(events[1].restBarrierAfter, true)
  await assert.rejects(editScore(source, { ...point, action: 'duration', index: 1, duration: '2' }), unsupported)
  await assert.rejects(editScore(source, { ...point, action: 'input', mode: 'insert', index: 0,
    duration: '4', pitch: "cs'" }), unsupported)
  const shorter = await editScore(source, { ...point, action: 'duration', index: 0, duration: '8' })
  assert.equal(shorter.source, source.replace("c'4", "c'8 r8"))
  assert.deepEqual(await changes(shorter.source), [[0, 120], [1920, 60]])
  assert.equal((await listEvents(shorter.source))[3].beatTempo.anchor, 'm:1/tempo.0')
})

test('a projected part cannot silently lose the tempo of an omitted staff', async () => {
  const quartet = emptyScore('quartet', 'Tempo').replace('violinTwo.1 = { R1 }', 'violinTwo.1 = { ' + first + ' }')
  const { source } = await tempo(quartet, { ...lento, stream: 'violinTwo' })
  const part = await projectPart(source, 'violinTwo')
  assert.deepEqual(await changes(part.source), await changes(source))
  await assert.rejects(projectPart(source, 'violinOne'), unsupported)
})

test('a later measure starts its own tempo numbering, preserving an earlier tie and inherited tempo', async () => {
  const original = score("c'4 d'4~ d'4 f'4")
  const first = await tempo(original, { bpm: 80, unit: '4' })
  const { source } = await tempo(first.source, { bar: '2', index: 1, unit: '4', bpm: 100 })
  const events = await listEvents(source)
  assert.equal(events[1].tied, true)
  assert.deepEqual(eventAt(events, 'upper', 1, '2').tempo, inherited(80))
  assert.equal(eventAt(events, 'upper', 1, '2').beatTempo.anchor, 'm:2/tempo.0')
  assert.deepEqual(await changes(source), [[0, 120], [1920, 80], [4800, 100]])
  const changed = await editScore(source, { ...point, action: 'pitch', pitch: "ef'" })
  assert.equal(changed.source, source.replace("d'4~", "ef'4~").replace("80 d'4", "80 ef'4"))
  assert.deepEqual(await changes(changed.source), await changes(source))
})

test('bar starts, tempo ramps, unplayable values, duplicates, nested time and repeats stay protected', async () => {
  const original = score()
  for (const fields of [{ atBeat: 'true', ...lento }, { remove: true }, { index: 7, ...lento }, { head: 1, ...lento }])
    await assert.rejects(tempo(original, fields), invalid)
  for (const fields of [{ index: 0 }, { voice: 2 }, { label: 'rit.' }, { label: 'accel.' }, { unit: '128', bpm: 1 }])
    await assert.rejects(tempo(original, { ...lento, ...fields }), unsupported)
  const repeat = original.replace(/\\(upper|lower)\.1 \|/g, '\\repeat volta 2 { \\$1.1 | }')
  const duplicate = score("c'4 d'4 \\tempo 4=60 e'4 f'4", 'c4 d4 \\tempo 4=60 e4 f4')
  const tuplet = score("\\tuplet 3/2 { c'8 d'8 e'8 } f'4 g'4 a'4")
  for (const source of [repeat, duplicate, tuplet]) {
    assert.ok(!(await listEvents(source))[2].beatTempo)
    await assert.rejects(tempo(source, lento), unsupported)
  }
  assert.deepEqual(await changes((await tempo(repeat, { ...lento, atBeat: false })).source), [[0, 60]])
  const marked = repeat.replace("e'4", "\\tempo 4=90 e'4")
  const events = await listEvents(marked)
  assert.deepEqual(events.at(-1).tempo, inherited(90))
  assert.ok(events.every(e => !e.beatTempo))
  const start = await tempo(marked, { ...lento, atBeat: false })
  assert.deepEqual(await changes(start.source), [[0, 60], [1920, 90], [3840, 60], [5760, 90]])
})
