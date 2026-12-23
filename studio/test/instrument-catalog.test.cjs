'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { instrumentCatalog } = require('../renderer/instrument-catalog.js')
const { emptyScore } = require('../templates.cjs')
const { check, inspect, engrave, playback, exportScore } = require('../engine.cjs')
const { editEnsemble, readEnsemble } = require('../ensemble.cjs')
const { parseMidi } = require('../renderer/player-midi.js')

// Program numbers are zero-based. Each unpitched part uses channel 10 on its own port.
const programs = {
  piccolo: 72, flute: 73, altoFlute: 73, bassFlute: 73, oboe: 68, englishHorn: 69,
  clarinet: 71, clarinetBb: 71, clarinetA: 71, clarinetEb: 71, bassClarinet: 71, bassoon: 70, contrabassoon: 70,
  sopranoSax: 64, altoSax: 65, tenorSax: 66, baritoneSax: 67, recorder: 74,
  panFlute: 75, ocarina: 79, harmonica: 22,
  horn: 60, trumpet: 56, mutedTrumpet: 59, cornet: 56, flugelhorn: 56,
  trombone: 57, bassTrombone: 57, tuba: 58, euphonium: 58,
  violin: 40, viola: 41, cello: 42, contrabass: 43, harp: 46, guitar: 24, steelStringGuitar: 25,
  electricGuitar: 27, jazzGuitar: 26, uprightBass: 32, electricBass: 33, fretlessBass: 35,
  banjo: 105, sitar: 104, koto: 107,
  piano: 0, electricPiano: 4, clavinet: 7, harpsichord: 6, organ: 19, drawbarOrgan: 16,
  reedOrgan: 20, celesta: 8, accordion: 21, concertina: 23, synthPad: 89,
  timpani: 47, glockenspiel: 9, xylophone: 13, marimba: 12, vibraphone: 11,
  tubularBells: 14, handbells: 112, kalimba: 108, steelDrums: 114,
  soprano: 52, mezzoSoprano: 52, alto: 52, tenor: 52, baritone: 52, bass: 52, choir: 52,
}
const drums = { drums: ['sn', 38], cymbals: ['cymc', 49], bassDrum: ['bd', 36] }
const families = ['winds', 'brass', 'strings', 'keys', 'percussion', 'voices']

test('one catalog for the renderer and CLI, with stable IDs and distinct printable labels', async () => {
  assert.equal((await import('../renderer/instrument-catalog.js')).instrumentCatalog, instrumentCatalog)
  for (const field of ['instrument', 'name', 'de', 'short']) {
    assert.equal(new Set(instrumentCatalog.map(p => p[field])).size, instrumentCatalog.length, field)
    for (const p of instrumentCatalog) assert.match(p[field], /^[^"\\{}%\r\n]+$/)
  }
  assert.deepEqual(new Set(instrumentCatalog.map(p => p.family)), new Set(families))
  assert.deepEqual(new Set(instrumentCatalog.map(p => p.instrument)), new Set(Object.keys({ ...programs, ...drums })))
  for (const p of instrumentCatalog) {
    assert.match(p.instrument, /^[a-z][a-zA-Z]*$/)
    assert.ok(['staff', 'drum', 'piano'].includes(p.kind))
    if (p.kind === 'drum') {
      assert.equal(p.clef, 'percussion')
      assert.ok(!('sound' in p))
    } else {
      assert.match(p.sound, /^[a-z0-9 ()-]+$/)
      assert.match(p.clef, /^(treble|bass)(_8)?$|^alto$/)
      if (p.kind === 'piano') assert.equal(p.clef, 'treble')
    }
  }
})

test('the existing orchestral, chamber and jazz parts keep their names and sounds', async () => {
  for (const key of ['orchestra', 'quartet', 'jazz']) {
    const source = emptyScore(key, 'Ensemble')
    const { parts } = await inspect(source)
    for (const part of parts) {
      const base = part.name.replace(/ (I+|\d+)$/, '').replace(/^Contrabasses$/, 'Contrabass')
      const match = instrumentCatalog.find(p => p.name === base || p.name + 's' === base)
      assert.ok(match, part.name)
      assert.equal(match.sound ?? null, part.instrument)
      assert.equal(match.kind === 'drum', part.percussion)
      assert.equal(match.kind === 'piano' ? 2 : 1, part.staves)
      if (match.instrumentId) assert.ok(source.includes('%@instrument ' + match.instrumentId))
    }
  }
})

test('renamed and reordered parts keep distinct MusicXML identities with shared MIDI programs', async () => {
  const variants = {
    altoFlute: 'wind.flutes.flute.alto', bassFlute: 'wind.flutes.flute.bass',
    clarinetBb: 'wind.reed.clarinet.bflat', clarinetA: 'wind.reed.clarinet.a', clarinetEb: 'wind.reed.clarinet.eflat',
    bassClarinet: 'wind.reed.clarinet.bass', contrabassoon: 'wind.reed.contrabassoon',
    cornet: 'brass.cornet', flugelhorn: 'brass.flugelhorn', bassTrombone: 'brass.trombone.bass',
    euphonium: 'brass.euphonium', handbells: 'pitched-percussion.handbells',
    mezzoSoprano: 'voice.mezzo-soprano', baritone: 'voice.baritone',
  }
  const ids = Object.keys(variants)
  const initial = await editEnsemble(emptyScore('piano', 'Variants'), {
    action: 'ensemble', parts: ids.map(instrument => ({ instrument })), remove: ['upper'],
  })
  const parts = (await readEnsemble(initial.source)).reverse().map(({ id }, i) => ({ id, name: 'Solo ' + (i + 1) }))
  const renamed = await editEnsemble(initial.source, { action: 'ensemble', parts })
  const xml = (await exportScore(renamed.source, 'musicxml')).toString()
  const sounds = Array.from(xml.matchAll(/<instrument-sound>([^<]+)<\/instrument-sound>/g), m => m[1])
  const midi = Array.from(xml.matchAll(/<midi-program>(\d+)<\/midi-program>/g), m => Number(m[1]))
  const order = ids.reverse()
  assert.deepEqual(sounds, order.map(id => variants[id]))
  assert.deepEqual(midi, order.map(id => programs[id] + 1))
})

// One score per family keeps MIDI channel allocation realistic. Different
// notes distinguish staves sharing the same program in the same chord.
function ensemble(parts, language) {
  const definitions = [], assemblies = [], players = [], expected = []
  for (const [i, p] of parts.entries()) {
    const stream = 'part' + String.fromCharCode(65 + i)
    const props = ['instrumentName = "' + p[language] + '"', 'shortInstrumentName = "' + p.short + '"']
    if (p.sound) props.push('midiInstrument = "' + p.sound + '"')
    const cls = p.kind === 'piano' ? 'PianoStaff' : p.kind === 'drum' ? 'DrumStaff' : 'Staff'
    if (p.instrumentId) players.push('%@instrument ' + p.instrumentId)
    const prefix = '\\new ' + cls + ' \\with { ' + props.join(' ') + ' } '
    players.push(prefix + (p.kind === 'piano'
      ? '<< \\new Staff \\' + stream + ' \\new Staff \\' + stream + 'Lower >>' : '\\' + stream))
    for (const lower of (p.kind === 'piano' ? [false, true] : [false])) {
      const id = stream + (lower ? 'Lower' : '')
      const drum = drums[p.instrument], clef = lower ? 'bass' : p.clef
      const note = drum ? drum[0] : 'cdefgab'[i % 7] + "'".repeat((lower ? 0 : 1) + Math.floor(i / 7))
      const key = drum ? drum[1] : (lower ? 48 : 60) + Math.floor(i / 7) * 12 + [0, 2, 4, 5, 7, 9, 11][i % 7]
      const settings = drum ? '' : '\\clef "' + clef + '" \\key c \\major '
      const tempo = assemblies.length ? '' : ' \\tempo 4 = 96'
      definitions.push(id + '.1 = ' + (drum ? '\\drummode ' : '') + '{ ' + note + '1 }')
      assemblies.push(id + ' = { ' + settings + '\\time 4/4' + tempo + ' \\' + id + '.1 | \\bar "|." }')
      expected.push([key, drum ? 'drum' : programs[p.instrument]])
    }
  }
  const source = ['\\version "2.26.0"', '\\language "english"', '\\header { title = "Ensemble" tagline = ##f }',
    ...definitions, ...assemblies, '\\score { <<', ...players, '>> \\layout {} \\midi {} }', ''].join('\n')
  return { source, expected }
}

for (const family of families) {
  test('native labels, notation and General MIDI programs for ' + family, async () => {
    const parts = instrumentCatalog.filter(p => p.family === family)
    for (const language of ['name', 'de']) {
      const { source, expected } = ensemble(parts, language)
      const verdict = await check(source)
      assert.deepEqual(verdict.errors, [])
      assert.deepEqual(verdict.warnings, [])
      const verified = { verified: true }
      const [info, layout, { midi, bar_map }] = await Promise.all([
        inspect(source, verified), engrave(source, verified), playback(source, verified),
      ])
      assert.deepEqual(info.parts.map(p => [p.name, p.short_name, p.instrument, p.staves, p.percussion]),
        parts.map(p => [p[language], p.short, p.sound ?? null, p.kind === 'piano' ? 2 : 1, p.kind === 'drum']))
      assert.deepEqual(layout.warnings, [])
      const heads = layout.pages.flatMap(p => p.anchors).filter(a => a.role === 'note_head')
      assert.deepEqual(new Set(heads.map(h => h.a)), new Set(info.streams.map(s => 'n:' + s + '.1:0/h0')))
      const notes = parseMidi(midi, bar_map).notes
      // The native player can shorten a wind note for breathing.
      assert.ok(notes.every(n => n.time === 0 && n.end >= 2.25 && n.end <= 2.5))
      assert.deepEqual(notes.map(n => [n.key, n.channel % 16 === 9 ? 'drum' : n.program]).sort(), expected.sort())
    }
  })
}
