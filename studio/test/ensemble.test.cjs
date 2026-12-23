'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const path = require('node:path')
const { readEnsemble, editEnsemble } = require('../ensemble.cjs')
const { emptyScore, templates } = require('../templates.cjs')
const { engrave, inspect, check, playback } = require('../engine.cjs')
const { parseMidi } = require('../renderer/player-midi.js')

const edit = (source, parts, extra) => editEnsemble(source, { action: 'ensemble', parts, ...extra })
const piano = { id: 'upper' }
const flute = { instrument: 'flute', name: 'Flöte' }

test('a flute above piano and drums below can be added and removed losslessly in all templates', async () => {
  for (const key of templates) {
    const source = key === 'example' ? await fs.readFile(path.join(__dirname, '../templates/score.ly'), 'utf8') :
      emptyScore(key, '🎹 ' + key)
    const parts = await readEnsemble(source)
    const upper = parts.find(p => p.id === 'upper')
    if (upper) assert.deepEqual(upper.streams, ['upper', 'lower'])
    const added = await edit(source, [flute, ...parts, { instrument: 'drums' }])
    const current = await readEnsemble(added.source)
    assert.equal(current[0].name, 'Flöte', key)
    assert.equal(current.at(-1).kind, 'drum')
    assert.deepEqual(current.slice(1, -1), parts)
    assert.deepEqual((await check(added.source)).errors, [])
    const restored = await edit(added.source, parts, { remove: [current[0].id, current.at(-1).id] })
    assert.equal(restored.source, source, key)
  }
})

test('name, abbreviation and sound change only their literal values, retaining the selected hand and pitch', async () => {
  const source = emptyScore('piano', 'Piano').replace('upper.1 = { R1 }', "upper.1 = { c'1 } % Piano")
    .replace('lower.1 = { R1 }', 'lower.1 = { c1 }')
    .replace('\\score {', '% \\score { \\new Staff \\lower }\n\\score {')
    .replaceAll('\n', '\r\n')
  const target = { stream: 'lower', bar: '1', index: 0, head: 0 }
  const changed = await edit(source, [{ ...piano, name: 'Bühne & Chor', short: 'B.', sound: 'church organ' }], target)
  assert.deepEqual(changed.focus, target)
  assert.equal(changed.source, source.replace('instrumentName = "Piano"', 'instrumentName = "Bühne & Chor"')
    .replace('Pno.', 'B.').replace('acoustic grand', 'church organ'))
  const { midi, bar_map } = await playback(changed.source)
  assert.deepEqual(parseMidi(midi, bar_map).notes.map(n => [n.key, n.program]).sort(), [[48, 19], [60, 19]])
  assert.match((await engrave(changed.source)).pages[0].svg, /data-role="instrument_name"/)
})

test('a new pair of flutes has independent names and streams, with a bracket separate from the piano brace', async () => {
  const source = emptyScore('piano', 'Trio')
  const next = await edit(source, [piano, { ...flute, name: 'Flöte I' }, { ...flute, name: 'Flöte II', join: true }], { selected: 2 })
  const parts = await readEnsemble(next.source)
  assert.deepEqual(parts.map(p => p.join), [false, false, true])
  assert.equal(next.focus.stream, parts[2].id)
  assert.notEqual(parts[1].id, parts[2].id)
  assert.equal((await inspect(next.source)).parts.length, 3)
  const moved = await edit(next.source, [parts[1], parts[2], parts[0]])
  assert.equal(moved.source.match(/\\new StaffGroup/g).length, 1)
  assert.deepEqual((await inspect(moved.source)).streams, [parts[1].id, parts[2].id, 'upper', 'lower'])
  assert.deepEqual((await check(moved.source)).errors, [])
})

test('special instrument annotations travel with the staff, including when a group is split', async () => {
  const source = emptyScore('piano', 'Duo')
  const duo = await edit(source, [piano, { instrument: 'bassClarinet', join: true }])
  const [a, b] = await readEnsemble(duo.source)
  const again = await edit(duo.source, [{ ...b, join: false }, a])
  assert.match(again.source, /%@instrument wind\.reed\.clarinet\.bass\n +\\new Staff \\with \{ instrumentName = "Bass Clarinet"/)
  assert.deepEqual((await check(again.source)).errors, [])
})

test('refuse implicit removals, invalid joins, ambiguous score blocks, injected names and untrusted sounds', async () => {
  const source = emptyScore('piano', 'Schutz')
  for (const rows of [[], [flute], [piano, piano], [piano, { id: 'lower' }],
    [{ ...piano, join: true }], [{ ...piano, name: '" \\new Staff' }], [{ ...piano, short: 'A\nB' }],
    [{ ...piano, sound: 'oboe" }' }], [piano, { instrument: 'notHere' }],
    [piano, { instrument: 'drums', sound: 'flute' }]]) {
    await assert.rejects(edit(source, rows), { code: 'invalid_edit' })
  }
  await assert.rejects(edit(source, [piano], { remove: ['upper'] }), { code: 'invalid_edit' })
  await assert.rejects(edit(source.replace('\\new PianoStaff', '% kept\n  \\new PianoStaff'), [piano, flute]),
    { code: 'unsupported_edit' })
  const music = source.replace('upper.1 = { R1 }', "upper.1 = { g'1 }")
  await assert.rejects(edit(music, [flute], { remove: ['upper'] }), /unmarked rests/)
})
