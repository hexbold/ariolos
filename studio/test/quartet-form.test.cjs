'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { appendBar } = require('../append-bar.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { check, inspect, engrave, playback, exportScore } = require('../engine.cjs')
const { projectPart } = require('../ensemble.cjs')
const { parseMidi } = require('../renderer/player-midi.js')

const parts = [
  { stream: 'violinOne', name: 'Violin I', instrument: 'violin', program: 40, octave: "''", c: 72,
    bars: ['g', 'c', 'defgabc', 'e', 'f', 'a', 'c'] },
  { stream: 'violinTwo', name: 'Violin II', instrument: 'violin', program: 40, octave: "'", c: 60,
    bars: ['d', 'g', 'bagedef', 'c', 'e', 'a', 'g'] },
  { stream: 'violaPart', name: 'Viola', instrument: 'viola', program: 41, octave: '', c: 48,
    bars: ['b', 'e', 'ggcdeff', 'a', 'g', 'd', 'e'] },
  { stream: 'celloPart', name: 'Cello', instrument: 'cello', program: 42, octave: ',', c: 36,
    bars: ['g', 'c', 'cdfgcde', 'd', 'f', 'b', 'c'] },
]
const played = [0, 1, 2, 3, 4, 2, 3, 5, 6]
const scale = { c: 0, d: 2, e: 4, f: 5, g: 7, a: 9, b: 11 }

async function quartet() {
  let source = emptyScore('quartet', 'Wechselspiel')
  for (let i = 1; i < 6; i++) source = (await appendBar(source, { action: 'append' })).source
  async function edit(action, n, fields, stream = 'violaPart', index = 0) {
    source = (await editScore(source, { action, stream, bar: String(n), index, ...fields })).source
  }
  await edit('pickup', 1, { value: '8' })
  await edit('meterChange', 2, { meter: '7/8', groups: [3, 2, 2] })
  for (const { stream, bars, octave } of parts) {
    for (const [bar, notes] of bars.entries()) {
      const duration = bar === 1 ? '1' : bar === 0 || bar === 2 ? '8' : '2..'
      for (let i = 0; i < notes.length; i++)
        await edit('input', bar, { pitch: notes[i] + octave, duration }, stream, i)
    }
  }
  await edit('rehearsal', 1, { value: '', automatic: true })
  await edit('repeat', 2, { count: 2, end: '5', endings: ['4', '5'] })
  await edit('rehearsal', 2, { value: 'Tanz' }, 'celloPart')
  await edit('rehearsal', 5, { value: '', automatic: true }, 'violinTwo')
  return source
}

// Compare written positions, including the two violins which share a MIDI
// instrument but have distinct melodies, staff IDs and playback channels.
async function notation(source, players = parts) {
  const { makeIndex, hitObject } = await import('../renderer/notation.js')
  const [summary, events, { pages }] = await Promise.all([inspect(source), listEvents(source), engrave(source)])
  assert.deepEqual(summary.barLabels, ['0', '1', '2', '3', '4', '5', '6'])
  assert.deepEqual(summary.streams, players.map(p => p.stream))
  assert.equal(summary.parts.length, players.length)
  const names = [...pages[0].svg.matchAll(/data-role="instrument_name"[^>]* aria-label="([^"]+)"/g)]
  assert.deepEqual(names.map(m => m[1]), players.map(p => p.name))
  const index = makeIndex({ pages, summary }, events)
  const marks = index.marks.flat()
  const hit = (page, a) => hitObject(index, page, a.left + a.width / 2, a.top + a.height / 2, 1040, 1471)
  const rehearsals = marks.filter(m => m.role === 'rehearsal')
  const brackets = marks.filter(m => /^r:0\/e[01]$/.test(m.anchor.a))
  assert.deepEqual(rehearsals.map(m => [m.event.bar, m.value]), [['1', 'A'], ['2', 'Tanz'], ['5', 'B']])
  assert.deepEqual(brackets.map(m => [m.event.bar, m.anchor.a]), [['4', 'r:0/e0'], ['5', 'r:0/e1']])
  for (const mark of marks.filter(m => ['rehearsal', 'repeat', 'beam'].includes(m.role)))
    assert.ok(hit(mark.page, mark.anchor)?.mark === mark, mark.anchor.a)

  const columns = new Map()
  for (const [staff, { name, instrument, stream, bars, octave }] of players.entries()) {
    const part = summary.parts[staff]
    assert.equal(part.name, name)
    assert.equal(part.instrument, instrument)
    assert.deepEqual(part.streams, [stream])
    assert.deepEqual(part.stream_staves, { [stream]: 1 })
    const signs = marks.filter(m => m.event.stream === stream)
    const beams = signs.filter(m => m.role === 'beam')
    assert.deepEqual(beams.map(m => [m.event.bar, m.event.index, m.last.index]),
      [['2', 0, 2], ['2', 3, 4], ['2', 5, 6]], name)
    for (const [bar, id] of [['2', 'r:0/start'], ['4', 'r:0/e0/end']])
      assert.ok(signs.some(m => m.event.bar === bar && m.anchor.a === id), name + ' ' + id)
    for (const [bar, notes] of bars.entries()) {
      for (let i = 0; i < notes.length; i++) {
        const id = 'n:' + stream + '.' + bar + ':' + i
        const event = index.byID.get(id)
        assert.deepEqual(event.pitches, [notes[i] + octave], id)
        assert.equal(event.staff.id, staff, id)
        assert.equal(event.box.n, bar, id)
        const head = event.heads[0]
        assert.ok(hit(event.page, head)?.event === event, id)
        const key = bar + ':' + i
        const x = head.left + head.width / 2, y = head.top + head.height / 2
        if (staff) {
          const previous = columns.get(key)
          assert.equal(event.page, previous.page, id)
          assert.ok(Math.abs(x - previous.x) < 0.00001 && y > previous.y, id)
        }
        columns.set(key, { page: event.page, x, y })
      }
    }
  }
  assert.equal(index.ordered.length, columns.size * players.length)
  return { summary, events }
}

async function performed(source) {
  const { bar_map, midi } = await playback(source)
  assert.deepEqual(await exportScore(source, 'midi'), midi)
  assert.deepEqual(bar_map.measures.map(m => m.time), ['4/4', '4/4', '7/8', '7/8', '7/8', '7/8', '7/8'])
  assert.deepEqual(bar_map.bars.map(b => b.n), played)
  assert.deepEqual(bar_map.bars.map(b => b.measure), played)
  assert.deepEqual(bar_map.bars.map(b => b.end_tick - b.tick), played.map(n => n === 0 ? 480 : n === 1 ? 3840 : 3360))
  assert.ok(midi.includes(Buffer.from('ff58040703', 'hex')))
  const { notes } = parseMidi(midi, bar_map)
  assert.deepEqual([...new Set(notes.map(note => note.channel))].sort(), [0, 1, 2, 3])
  // Build expectations without the played bar map, in eighths
  // at 96 bpm. Check both ends of all notes through the repeat jump.
  const beat = 60 / 96 / 2
  for (const [channel, { bars, program, c, name }] of parts.entries()) {
    let pos = 0
    const expected = []
    for (const n of played) {
      const length = n === 0 || n === 2 ? 1 : n === 1 ? 8 : 7
      for (const pitch of bars[n]) {
        expected.push([program, c + scale[pitch], pos * beat, (pos + length) * beat])
        pos += length
      }
    }
    const actual = notes.filter(n => n.channel === channel).map(n => [n.program, n.key, n.time, n.end])
    assert.deepEqual(actual, expected, name)
  }
}

// In each MusicXML document the first written staff carries global labels.
async function writtenParts(source, players = parts) {
  const xml = (await exportScore(source, 'musicxml')).toString('utf8')
  const instruments = new Map(Array.from(xml.matchAll(/<score-part id="([^"]+)">([\s\S]*?)<\/score-part>/g),
    ([, id, header]) => [id, /<part-name>([^<]+)<\/part-name>/.exec(header)[1]]))
  const written = [...xml.matchAll(/<part id="([^"]+)">([\s\S]*?)<\/part>/g)]
  assert.deepEqual(written.map(([, id]) => instruments.get(id)), players.map(p => p.name))
  for (const [, id, body] of written) {
    const part = players.find(p => p.name === instruments.get(id))
    assert.ok(part, id)
    const bars = [...body.matchAll(/<measure number="(\d+)"[^>]*>([\s\S]*?)<\/measure>/g)]
    assert.deepEqual(bars.map(m => +m[1]), [0, 1, 2, 3, 4, 5, 6], part.name)
    assert.match(bars[0][0], /implicit="yes"/)
    if (part === players[0]) {
      assert.match(bars[1][2], /<rehearsal>A<\/rehearsal>/)
      assert.match(bars[2][2], /<words>Tanz<\/words>/)
      assert.match(bars[5][2], /<rehearsal>B<\/rehearsal>/)
    }
    assert.match(bars[2][2], /<beats>7<\/beats>\s*<beat-type>8<\/beat-type>/)
    assert.deepEqual(Array.from(bars[2][2].matchAll(/<beam [^>]+>(\w+)<\/beam>/g), m => m[1]),
      ['begin', 'continue', 'end', 'begin', 'end', 'begin', 'end'])
    assert.match(bars[2][2], /<repeat direction="forward"/)
    assert.match(bars[4][2], /<ending number="1" type="start"/)
    assert.match(bars[4][2], /<repeat direction="backward"/)
    assert.match(bars[5][2], /<ending number="2" type="start"/)
    for (const [, n, measure] of bars) {
      const pitches = [...measure.matchAll(/<step>([A-G])<\/step>\s*<octave>(\d+)<\/octave>/g)]
      assert.deepEqual(pitches.map(([, step, octave]) => 12 * (+octave + 1) + scale[step.toLowerCase()]),
        Array.from(part.bars[n], step => part.c + scale[step]), part.name + ' ' + n)
    }
  }
}

// A projected instrument keeps its source identity and music.
// Ignore page coordinates and MIDI channel reassignment in the solo score.
async function individualParts(source) {
  const [full, events, { midi, bar_map }] = await Promise.all([inspect(source), listEvents(source), playback(source)])
  const notes = parseMidi(midi, bar_map).notes
  const written = event => [event.stream, event.bar, event.index, event.onset, event.duration, event.pitches, event.clef, event.meter]
  const attack = note => [note.program, note.key, note.time, note.end, note.velocity]
  for (const [channel, player] of parts.entries()) {
    const { source: solo, part } = await projectPart(source, player.stream)
    assert.equal(part.name, player.name)
    const [{ summary, events: extracted }, soloAudio, file, pdf] = await Promise.all([
      notation(solo, [player]), playback(solo), exportScore(solo, 'midi'), exportScore(solo, 'pdf'),
      writtenParts(solo, [player]),
    ])
    assert.equal(summary.title, full.title)
    assert.deepEqual(summary.parts, [full.parts[channel]])
    assert.deepEqual(extracted.map(written), events.filter(e => e.stream === player.stream).map(written), player.name)
    assert.deepEqual(soloAudio.bar_map.bars, bar_map.bars, player.name)
    assert.deepEqual(file, soloAudio.midi)
    assert.deepEqual(parseMidi(file, soloAudio.bar_map).notes.map(attack),
      notes.filter(note => note.channel === channel).map(attack), player.name)
    assert.equal(pdf.subarray(0, 5).toString(), '%PDF-')
  }
}

test('quartet · a pickup, 4/4 to 3+2+2 eighths, two endings and rehearsal marks across all four players', async t => {
  const source = await quartet()
  const { errors, warnings } = await check(source)
  assert.deepEqual(errors, [])
  assert.deepEqual(warnings, [])
  await t.test('score geometry, rehearsal letters, labels and clickable repeat signs', () => notation(source))
  await t.test('performed measures and the actual notes in each MIDI channel', () => performed(source))
  await t.test('part names, pitches, pickup, beams and endings in the full MusicXML score', () => writtenParts(source))
  await t.test('four parts match the score in notation, labels, MIDI and MusicXML and each produces a PDF',
    () => individualParts(source))
})
