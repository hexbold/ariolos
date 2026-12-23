'use strict'

// Bars whose music visits the other staff of the piano (\change Staff): an edit
// of their notes is refused with its reason, whole bars move with their
// changes, and edits elsewhere leave them alone.
const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { check, engrave, playback } = require('../engine.cjs')
const { previewEdit } = require('../session.cjs')

const lower = '\\change Staff = "lower"', upper = '\\change Staff = "upper"'
const visit = `c''8 g'8 ${lower} e8 c8 ${upper} c''4 r4`
const back = `c4 ${upper} e'4 g'4 ${lower} c4`
const hands = {
  upper: ["c''4 d''4 e''4 f''4", visit, "g'2 r2", "c''4 d''4 e''2", 'R1'],
  lower: ['c2 g,2', 's2 c4 r4', 'c2 r2', back, 'R1'],
}
function piano({ upper, lower }) {
  const bars = upper.map((music, i) => `upper.${i + 1} = { ${music} }\nlower.${i + 1} = { ${lower[i]} }`)
  let source = emptyScore('piano', 'Visit').replace(/upper\.1 = \{ R1 \}\s*lower\.1 = \{ R1 \}/, () => bars.join('\n\n'))
  for (const hand of ['upper', 'lower']) {
    source = source.replace(`\\${hand}.1 |`, upper.map((_, i) => `\\${hand}.${i + 1} |`).join(' '))
      .replace(`\\new Staff \\${hand}`, `\\new Staff = "${hand}" \\${hand}`)
  }
  return source
}
const score = piano(hands)
const without = (row, i) => row.filter((_, n) => n !== i)

test('the engine reads, draws and plays the score', async () => {
  const [verdict, { pages }, { midi }] = await Promise.all([check(score), engrave(score), playback(score)])
  assert.deepEqual(verdict.errors, [])
  assert.equal(verdict.engravable, true)
  assert.ok(pages.flatMap(p => p.anchors).some(a => a.a.startsWith('n:upper.2:2')))
  assert.ok(midi.length > 0)
})

test('an edit of notes in such a bar is refused with its reason', async () => {
  const reason = bar => ({ code: 'unsupported_edit',
    message: `Bar ${bar} has notes on the other staff (\\change Staff). Edit it in score.ly.` })
  const at = (bar, index, stream = 'upper') => ({ stream, bar, index })
  const changes = [
    { action: 'pitch', pitch: "a'" }, { action: 'transpose', semitones: 1 }, { action: 'delete' }, { action: 'rest' },
    { action: 'add', pitch: "a'" }, { action: 'duration', duration: '4' }, { action: 'articulation', value: '-.' },
    { action: 'dynamic', value: 'f' }, { action: 'input', pitch: "a'", duration: '4' },
    { action: 'input', mode: 'insert', pitch: "a'", duration: '4' }, { action: 'tuplet' }, { action: 'addVoice' },
    { action: 'moveToVoice', voice: 2 }, { action: 'splitBar' }, { action: 'joinBars' },
  ]
  const requests = [
    ...changes.map(change => [2, { ...change, ...at('2', 2) }]),
    ...changes.map(change => [4, { ...change, ...at('4', 1, 'lower') }]),
    // The bar joins the one before it, or lies inside a range, or is where a range goes.
    [2, { action: 'joinBars', ...at('1', 0) }],
    [2, { action: 'transposeBars', bar: '1', endBar: '3', targetKey: 'd', direction: 'closest' }],
    [2, { action: 'staffRange', operation: 'place', streams: ['upper'], bar: '1', endBar: '1', to: { bar: '2' } }],
    [4, { action: 'staffRange', operation: 'move', streams: ['upper', 'lower'], bar: '4', endBar: '4', to: { bar: '5' } }],
  ]
  await Promise.all(requests.map(([bar, change]) =>
    assert.rejects(previewEdit(score, change), reason(bar), JSON.stringify(change))))
})

test('whole bars move with their changes of staff', async () => {
  const bars = async (change, expected) =>
    assert.equal((await previewEdit(score, { action: 'bars', ...change })).source, piano(expected))
  const each = edit => ({ upper: edit(hands.upper), lower: edit(hands.lower) })
  await Promise.all([
    bars({ operation: 'duplicate', bar: '2', endBar: '2' }, each(row => [...row.slice(0, 2), row[1], ...row.slice(2)])),
    bars({ operation: 'remove', bar: '2', endBar: '2' }, each(row => without(row, 1))),
    bars({ operation: 'remove', bar: '3', endBar: '3' }, each(row => without(row, 2))),
    bars({ operation: 'insert', bar: '2', count: 1 }, each(row => [...row.slice(0, 2), 'R1', ...row.slice(2)])),
  ])
})

test('edits of other bars, and of the staff that is visited, keep the changes', async () => {
  const edit = async (change, row, bar, music) => {
    const expected = { ...hands, [row]: hands[row].with(bar - 1, music) }
    assert.equal((await previewEdit(score, change)).source, piano(expected))
  }
  await Promise.all([
    edit({ action: 'pitch', stream: 'upper', bar: '1', index: 0, pitch: "a'" }, 'upper', 1, "a'4 d''4 e''4 f''4"),
    edit({ action: 'pitch', stream: 'upper', bar: '3', index: 0, pitch: "a'" }, 'upper', 3, "a'2 r2"),
    edit({ action: 'pitch', stream: 'lower', bar: '2', index: 1, pitch: 'd' }, 'lower', 2, 's2 d4 r4'),
    edit({ action: 'articulation', stream: 'upper', bar: '4', index: 0, value: '-.' }, 'upper', 4, "c''4-. d''4 e''2"),
  ])
})
