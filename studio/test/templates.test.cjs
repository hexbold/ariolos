'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const engine = require('../engine.cjs')
const { templates, starter } = require('../operations.cjs')

// Each list contains the staff count of each player, in score order.
const staffCounts = {
  empty: [1],
  piano: [2],
  quartet: [1, 1, 1, 1],
  orchestra: Array(30).fill(1),
  'violin-piano': [1, 2],
  'cello-piano': [1, 2],
  jazz: [1, 1, 2, 1, 1],
  example: [2],
}

for (const key of templates) {
  test('template ' + key + ' creates a playable Strict LilyPond score', async () => {
    const source = await starter('Étude $1', key)
    const verdict = await engine.check(source)
    assert.ok(verdict.parsed && verdict.engravable)
    assert.deepEqual(verdict.errors, [])
    assert.deepEqual(verdict.warnings, [])
    const info = await engine.inspect(source)
    assert.equal(info.title, 'Étude $1')
    assert.equal(info.bars, key === 'example' ? 4 : 1)
    assert.deepEqual(info.parts.map(part => part.staves), staffCounts[key])
    if (key !== 'example') {
      assert.equal(source.match(/ = (?:\\drummode )?\{ R1 \}$/gm)?.length, info.streams.length)
    }
    if (key === 'empty') {
      assert.equal(info.parts[0].name, null)
      assert.doesNotMatch(source, /instrumentName = /)
    }
    if (key === 'quartet') {
      assert.deepEqual(info.parts.map(p => p.instrument), ['violin', 'violin', 'viola', 'cello'])
      assert.match(source, /violaPart = \{\s+\\clef alto/)
    }
    if (key === 'jazz' || key === 'orchestra') {
      assert.equal(info.parts.filter(p => p.percussion).length, key === 'jazz' ? 1 : 2)
    }
    const layout = await engine.engrave(source)
    assert.deepEqual(layout.warnings, [])
    assert.equal(layout.display.fit.fits, true)
    assert.equal(layout.pages.length, 1)
    const play = await engine.playback(source)
    assert.equal(play.bar_map.bars.length, info.bars)
    assert.ok(play.bar_map.duration_seconds > 0)
    assert.equal(play.midi.toString('ascii', 0, 4), 'MThd')
  })
}

test('starter defaults to one empty bar and accepts only known keys', async () => {
  assert.deepEqual(templates, Object.keys(staffCounts))
  assert.equal(await starter('New'), await starter('New', 'empty'))
  await assert.rejects(starter('New', false), /template/)
  await assert.rejects(starter('New', 'constructor'), /template/)
})
