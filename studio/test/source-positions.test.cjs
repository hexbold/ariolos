'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { listEvents } = require('../edit.cjs')
const { engrave, inspect } = require('../engine.cjs')
const { makeIndex } = require('../renderer/notation.js')
const { sourcePositions } = require('../renderer/source-positions.js')

async function map(music) {
  const source = emptyScore('empty', 'Etüde 🎼')
    .replace('melody.1 = { R1 }', '% ' + music + '\nmelody.1 = { ' + music + ' }')
    .replaceAll('\n', '\r\n')
  const [layout, summary, events] = await Promise.all([
    engrave(source), inspect(source), listEvents(source, { sourceSpans: true }),
  ])
  const index = makeIndex({ ...layout, summary }, events)
  const { selection, target } = sourcePositions(source, index)
  const text = source.replaceAll('\r\n', '\n')
  function sign(token, role, anchor, opening = token, occurrence = 0) {
    let start = text.indexOf('melody.1 = ')
    for (let i = 0; i <= occurrence; i++) start = text.indexOf(token, start + 1)
    assert.ok(start > 0)
    const hit = target(start, start + token.length)
    assert.equal(hit?.mark?.role, role, token)
    assert.equal(hit.mark.anchor.a, 'n:melody.1:' + anchor)
    assert.equal(target(start + token.length - 1).mark, hit.mark)
    const range = selection(hit.event, hit.head, hit.mark)
    assert.equal(text.slice(range.start, range.end), opening)
    assert.equal(target(range.start, range.end, hit.mark).mark, hit.mark)
    return hit
  }
  return { sign, text, target, selection, index }
}

test('one dynamic can stop one hairpin, while a second starts at the same onset', async () => {
  const { sign, target, text } = await map("c'4\\p\\<(\\( d'4\\f\\>\\) e'4\\!\\< f'4)\\p")
  sign('\\f', 'dynamic', '1/m0')
  sign('\\>', 'hairpin', '1/m1')
  sign('\\!', 'hairpin', '1/m1', '\\>')
  sign('\\)', 'phraseSlur', '0/m3', '\\(')
  sign(')', 'slur', '0/m2', '(', 1)
  sign('\\<', 'hairpin', '2/m1', '\\<', 1)
  assert.equal(target(text.indexOf('\\p')), undefined)
  assert.equal(target(text.lastIndexOf('\\f'), text.lastIndexOf('\\>') + 1), undefined)
})

test('chord fingerings, head ties, text, tremolo and articulations land on distinct score objects', async () => {
  const { sign, target, text } = await map("<cs'!-1~ e'?-3 g'^5>4:32\\p-.^\"dolce 🎼\" <g' cs'>4 r8. d'16 e'4")
  assert.equal(sign('-3', 'fingering', '0/m2').head, 1)
  assert.equal(sign('^5', 'fingering', '0/m3').head, 2)
  assert.equal(sign('~', 'tie', '0/t0').head, 0)
  sign(':32', 'tremolo', '0/m0')
  sign('-.', 'articulation', '0/m5')
  sign('^"dolce 🎼"', 'text', '0/m6')
  assert.equal(target(text.lastIndexOf("e'?")).head, 1)
  assert.equal(target(text.lastIndexOf('r8.') + 3), undefined)
})

test('grace notes and both edges of a manual beam keep their printed addresses', async () => {
  const { sign } = await map("\\grace { b16 c'16 } c'8[ d'8] e'4~ e'4 f'4")
  sign("c'16", 'grace', '1/h0')
  sign(']', 'beam', '2/beam', '[')
  sign('~', 'tie', '4/t0')
})

test('a command in the assembly and two inline tempi address distinct printed signs', async () => {
  const { text, target, selection } = await map("c'4 \\tempo \"Calmo 🎼\" 4=60 d'4 e'4 \\tempo 8=140 f'4")
  for (const [command, anchor] of [['\\tempo 4 = 96', 'm:1/tempo'], ['\\tempo "Calmo 🎼" 4=60', 'm:1/tempo.0'],
    ['\\tempo 8=140', 'm:1/tempo.1']]) {
    const start = text.lastIndexOf(command)
    assert.ok(start >= 0)
    const hit = target(start + 2)
    assert.equal(hit?.mark?.anchor.a, anchor)
    const range = selection(hit.event, hit.head, hit.mark)
    assert.deepEqual(range, { start, end: start + command.length })
    assert.equal(target(range.start, range.end).mark, hit.mark)
  }
  assert.equal(target(text.indexOf('\\tempo')), undefined)
})

test('a pedal change and adjacent slurs preserve separately addressable endings and starts', async () => {
  const { sign } = await map("c'4\\sustainOn d'4 e'4\\sustainOff\\sustainOn f'4\\sustainOff")
  sign('\\sustainOff', 'pedal', '0/m0', '\\sustainOn')
  sign('\\sustainOn', 'pedal', '2/m1', '\\sustainOn', 1)
  sign('\\sustainOff', 'pedal', '2/m1', '\\sustainOn', 1)
  const slurs = await map("c'4( d'4)( e'4 f'4)")
  slurs.sign(')', 'slur', '0/m0', '(')
  slurs.sign('(', 'slur', '1/m1', '(', 1)
})

test('shared definitions, missing ranges and multi-event selections do not guess an address', () => {
  const e = { sourceSpan: { start: 5, end: 7, heads: [] } }
  const other = { sourceSpan: { start: 8, end: 10, heads: [] } }
  const { selection, target } = sourcePositions('🎵 \r\nr4 r4', { ordered: [other, e, {}, { ...e }] })
  assert.equal(target(4), undefined)
  assert.equal(target(4, 9), undefined)
  assert.equal(selection({}), undefined)
  assert.equal(target(7).event, other)
  assert.equal(target(9), undefined)
  assert.equal(sourcePositions('', null).target(0), undefined)
})
