'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { withEngine } = require('../engine-process.cjs')
const { exportScore, importScoreDetailed, playback } = require('../engine.cjs')
const { parseMidi } = require('../renderer/player-midi.js')

async function catalogue() {
  return withEngine(null, async ctx => JSON.parse(await ctx.run(['score', 'import', '--catalogue'])))
}

test('GM1 has 128 numbered programs and a separate percussion key map', async () => {
  const { instruments, drum_keys } = await catalogue()
  assert.deepEqual(instruments.map(i => i.program), Array.from({ length: 128 }, (_, i) => i))
  assert.equal(new Set(instruments.map(i => i.name)).size, 128)
  assert.deepEqual(drum_keys.map(k => k.key), Array.from({ length: 47 }, (_, i) => i + 35))
  for (const [index, name] of [[0, 'acoustic grand'], [4, 'electric piano 1'], [40, 'violin'],
    [46, 'orchestral harp'], [56, 'trumpet'], [71, 'clarinet'], [73, 'flute'], [127, 'gunshot']])
    assert.equal(instruments[index].name, name)
  assert.equal(instruments[4].sound, 'keyboard.piano.electric')
  assert.equal(instruments[5].sound, instruments[4].sound)
  assert.ok(instruments.every(i => typeof i.sound === 'string' && i.sound))
})

// Keep each fixture below the melodic channel limit. Deliberately neutral
// track names prevent name guessing from hiding the loss of a program.
function oneBar(parts) {
  const bars = [], voices = [], staves = []
  for (const [i, part] of parts.entries()) {
    const id = 'part' + String.fromCharCode(65 + i)
    bars.push(id + ".1 = { c'1 }")
    voices.push(id + ' = { \\clef treble \\key c \\major \\time 4/4 ' + (i ? '' : '\\tempo 4 = 96 ') + '\\' + id + '.1 | }')
    staves.push('\\new Staff \\with { instrumentName = "Part ' + (i + 1) +
      '" midiInstrument = "' + part.name + '" } \\' + id)
  }
  return ['\\version "2.26.0"', '\\language "english"', '\\header { title = "GM" tagline = ##f }',
    ...bars, ...voices, '\\score { <<', ...staves, '>> \\layout {} \\midi {} }', ''].join('\n')
}

async function playedPrograms(source) {
  const { midi, bar_map } = await playback(source)
  const notes = parseMidi(midi, bar_map).notes
  assert.ok(notes.every(note => note.channel % 16 !== 9))
  return notes.map(n => n.program).sort((a, b) => a - b)
}

test('all GM programs survive playback, MusicXML and MIDI import, including shared and absent IDs', async () => {
  const { instruments } = await catalogue()
  for (let start = 0; start < 128; start += 8) {
    const parts = instruments.slice(start, start + 8)
    const source = oneBar(parts)
    const programs = parts.map(p => p.program)
    assert.deepEqual(await playedPrograms(source), programs)
    const xml = await exportScore(source, 'musicxml')
    const numbers = [...xml.toString().matchAll(/<midi-program>(\d+)<\/midi-program>/g)]
    assert.deepEqual(numbers.map(m => Number(m[1])), programs.map(p => p + 1))
    const ids = [...xml.toString().matchAll(/<instrument-sound>([^<]+)<\/instrument-sound>/g)]
    assert.deepEqual(ids.map(m => m[1]), parts.map(p => p.sound).filter(Boolean))
    for (const format of ['musicxml', 'midi']) {
      const file = format === 'musicxml' ? xml : await exportScore(source, format)
      const imported = await importScoreDetailed(file, format)
      assert.deepEqual(await playedPrograms(imported.source), programs, format + ' programs ' + start + '–' + (start + 7))
    }
  }
})

test('MSCZ keeps programmed notes and leaves the choice of installed sound packs to the reader', async () => {
  const { instruments } = await catalogue()
  const programs = [0, 4, 5, 40, 43, 56, 61, 71, 73, 88, 113]
  const archive = await exportScore(oneBar(programs.map(p => instruments[p])), 'mscz')
  assert.ok(archive.includes('score.mscx'))
  assert.ok(!archive.includes('audiosettings.json'))
  for (const id of ['brass', 'new-age-synth', 'agogo-bells']) assert.ok(archive.includes('<Instrument id="' + id + '"'))
  for (const program of programs) assert.ok(archive.includes('<program value="' + program + '"'))
})
