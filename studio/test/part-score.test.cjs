'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { withEngine, parseJSON } = require('../engine-process.cjs')
const { check, inspect, engrave, playback, exportScore } = require('../engine.cjs')
const { starter } = require('../operations.cjs')
const { projectPart, editEnsemble, readEnsemble } = require('../ensemble.cjs')
const { editBarBlock } = require('../append-bar.cjs')
const { editScore } = require('../edit.cjs')
const { parseMidi } = require('../renderer/player-midi.js')

// Compare the native byte ranges, including inner whitespace, Unicode and
// the literal syntax of every selected note. Do not normalize the notation.
async function definitions(source, ids) {
  const input = Buffer.from(source)
  const { slices } = await withEngine(undefined, async ({ run }) =>
    parseJSON(await run(['score', 'parse', '--slices'], input)))
  return slices.filter(s => !ids || ids.includes(s.stream))
    .map(s => [s.stream, s.label, input.subarray(s.start, s.end)])
}

async function render(original, id) {
  const { source, part, parts } = await projectPart(original, id)
  assert.deepEqual(parts, await readEnsemble(original))
  assert.deepEqual(part, parts.find(p => p.id === id))
  const [before, after, summary, { pages }, { midi, bar_map }] = await Promise.all([
    definitions(original, part.streams), definitions(source), inspect(source), engrave(source), playback(source),
  ])
  assert.deepEqual(after, before)
  assert.equal(summary.parts.length, 1)
  assert.deepEqual(summary.parts[0].streams, part.streams)
  assert.deepEqual(summary.streams, part.streams)
  assert.deepEqual(await readEnsemble(source), [{ ...part, join: false }])
  return { source, part, pages, notes: parseMidi(midi, bar_map).notes, bars: bar_map.bars }
}

const duo = () => starter('Piano 🎼', 'violin-piano')
const change = async (source, action, bar, fields) => (await editScore(source, {
  action, stream: 'violinPart', bar, index: 0, ...fields,
})).source

test('one piano part keeps both hands, the pickup, grouped meter, key, tempo and both repeat endings', async () => {
  let score = (await editBarBlock(await duo(), { action: 'bars', operation: 'append', count: 3 })).source
  score = await change(score, 'meterChange', '2', { meter: '7/8', groups: [2, 2, 3] })
  score = await change(score, 'keyChange', '2', { key: 'g', mode: 'minor' })
  score = await change(score, 'pickup', '1', { value: '8.' })
  score = await change(score, 'tempo', '2', { label: 'Poco più', bpm: 123, unit: '4.' })
  score = await change(score, 'rehearsal', '3', { value: 'Strophe' })
  score = await change(score, 'repeat', '2', { end: '4', endings: ['3', '4'], count: 2 })
  score = score.replace('tagline =', 'composer = "Ada"\n  subtitle = "Duo"\n  tagline =')
    .replace('violinPart.1 = { R1 }', 'violinPart.1 = { a\'1^"Violine solo" } % violin comment')
    .replace('upper.1 = { R1 }', '% Piano 🎹\nupper.1 = {  e\'1^"Piano solo"  } % keep')
    .replace('lower.2 = { R2.. }', 'lower.2 = { c2.. }')
    .replace('upper.3 = { R2.. }', "upper.3 = { <g' b'>2..\\p }")
    .replace('lower.4 = { R2.. }', 'lower.4 = { d2.. }')
    .replaceAll('\n', '\r\n')
  const { part, source, pages, notes, bars } = await render(score, 'upper')
  assert.deepEqual(part.streams, ['upper', 'lower'])
  assert.equal(part.kind, 'piano')
  assert.doesNotMatch(source, /(?<!\r)\n|violinPart|Violine solo|violin comment/)
  assert.ok(source.includes('% Piano 🎹\r\nupper.1 = {  e\'1^"Piano solo"  } % keep'))
  assert.ok(source.includes('composer = "Ada"\r\n  subtitle = "Duo"'))
  assert.equal(source.match(/\\partial 8\./g).length, 2)
  assert.equal(source.match(/\\time 2,2,3 7\/8 \\key g \\minor/g).length, 2)
  assert.match(source, /\\tempo "Poco più" 4\. = 123 \\repeat volta 2/)
  assert.equal(source.match(/\\tempo/g).length, 2)
  const svg = pages.map(p => p.svg).join('')
  assert.match(svg, /data-role="text" data-a="n:upper\.1:0\/m0" aria-label="Piano solo"/)
  assert.match(svg, /data-role="tempo" data-a="m:2\/tempo" aria-label="Poco più"/)
  assert.match(svg, /data-role="rehearsal_mark" data-a="m:3\/mark" aria-label="Strophe"/)
  assert.match(svg, /data-role="volta" data-a="r:0\/e1"/)
  assert.equal((await exportScore(source, 'pdf')).subarray(0, 5).toString(), '%PDF-')
  const { midi, bar_map } = await playback(score)
  assert.deepEqual(bars.map(b => b.n), [0, 1, 2, 3, 2, 4])
  assert.deepEqual(bars, bar_map.bars)
  const music = ns => ns.map(n => [n.key, n.time, n.end, n.velocity, n.program])
  assert.deepEqual(music(notes), music(parseMidi(midi, bar_map).notes.filter(n => n.program === 0)))
  const violin = await render(score, 'violinPart')
  assert.deepEqual(violin.notes.map(n => n.program), [40])
  assert.match(violin.source, /Violine solo/)
  assert.doesNotMatch(violin.source, /Piano solo|% keep/)
})

test('the second orchestral group keeps instrument identity and playing instructions, drums stay percussion', async () => {
  const score = (await starter('Symphonie', 'orchestra'))
    .replace('bassTrombone.1 = { R1 }', 'bassTrombone.1 = { b,4->\\f c2.^"Solo" }')
    .replace('cymbalPart.1 = \\drummode { R1 }', 'cymbalPart.1 = \\drummode { cymc8->\\p r8 r4 r2 }')
    .replace('basses.1 = { R1 }', 'basses.1 = { f,1 }')
  const brass = await render(score, 'bassTrombone')
  assert.equal(brass.part.join, true)
  assert.match(brass.source, /%@instrument brass\.trombone\.bass\n +\\new Staff/)
  assert.doesNotMatch(brass.source, /StaffGroup|wind\.reed\.clarinet|cymbalPart/)
  assert.deepEqual(brass.notes.map(n => [n.key, n.program]), [[47, 57], [48, 57]])
  const signs = brass.pages.flatMap(p => p.anchors).filter(a => a.a.includes('/m')).map(a => a.role)
  assert.deepEqual(signs.sort(), ['articulation', 'dynamic', 'text'])
  const drums = await render(score, 'cymbalPart')
  assert.equal(drums.part.kind, 'drum')
  assert.doesNotMatch(drums.source, /\\key |\\clef |midiInstrument/)
  assert.deepEqual(drums.notes.map(n => [n.channel, n.key, n.drum]), [[9, 49, true]])
  const strings = await render(score, 'basses')
  assert.match(strings.source, /\\clef "bass_8"/)
  assert.deepEqual(strings.notes.map(n => [n.key, n.program]), [[41, 43]])
})

test('a single existing part returns the original score and a hand alone is not a part ID', async () => {
  const source = await starter('Piano', 'example')
  const { parts, part, source: unchanged } = await projectPart(source, 'upper')
  assert.deepEqual(parts, [part])
  assert.equal(unchanged, source)
  for (const id of ['lower', 'Upper', 'Piano', 'constructor', undefined, { id: 'upper' }])
    await assert.rejects(projectPart(source, id), { code: 'invalid_edit' })
  const controller = new AbortController()
  controller.abort()
  await assert.rejects(projectPart(source, 'upper', { signal: controller.signal }), { name: 'AbortError' })
})

test('projection never authorizes removal and never hides an invalid omitted part', async () => {
  const source = (await duo()).replace('violinPart.1 = { R1 }', "violinPart.1 = { a'1 }")
  const parts = [{ id: 'upper' }]
  const projected = await projectPart(source, 'upper')
  assert.doesNotMatch(projected.source, /violinPart/)
  for (const options of [{}, { project: true, projection: true, readOnly: true, allowMusic: true }]) {
    await assert.rejects(editEnsemble(source, { action: 'ensemble', parts, remove: ['violinPart'], ...options }, options),
      /unmarked rests/)
  }
  const invalid = source.replace("a'1", "a'2")
  assert.ok((await check(invalid)).errors.length)
  await assert.rejects(projectPart(invalid, 'upper'), { code: 'invalid_score' })
})
