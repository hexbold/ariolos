'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { check, engrave, playback } = require('../engine.cjs')

// Two simple piano staves. Comments contain lookalikes for both tokens and spans.
function piano(upper, lower = []) {
  const defs = upper.map((music, i) =>
    'upper.' + (i + 1) + ' = { ' + music + ' } % c4\\< d4\\!\n' +
    'lower.' + (i + 1) + ' = { ' + (lower[i] || 'R1') + ' }').join('\n')
  let score = emptyScore('piano', 'Étude 🎵').replace('upper.1 = { R1 }\nlower.1 = { R1 }', defs)
  for (const stream of ['upper', 'lower']) score = score.replace('\\' + stream + '.1 |',
    upper.map((_, i) => '\\' + stream + '.' + (i + 1) + ' |').join(' '))
  return score.replaceAll('\n', '\r\n')
}

const start = { stream: 'upper', bar: '1', index: 0 }
const destination = { stream: 'lower', bar: '1', index: 0 }
const nested = '\\tuplet 3/2 { c8 d8 \\tuplet 3/2 { e16 f16 g16 } } f2.'
const end = (index, bar = '1') => ({ bar, index })
const edit = (source, operation, endpoint, extra) =>
  editScore(source, { ...start, action: 'range', operation, end: endpoint, ...extra })

test('range transpose moves each head in the original snapshot, retaining accidentals, whitespace and other staves', async () => {
  const music = ["r4 <c'!  d'?>4\\p( e'2~", "e'4) r4 f'4 g'4"]
  const source = piano(music, music)
  const result = await edit(source, 'transpose', end(2, '2'), { index: 1, head: 1, semitones: 1 })
  assert.equal(result.source, piano(["r4 <cs'!  ds'?>4\\p( f'2~", "f'4) r4 fs'4 g'4"], music))
  assert.deepEqual(result.focus, { ...start, index: 1, head: 1 })
  assert.ok((await engrave(result.source)).pages.length)
  assert.notDeepEqual((await playback(result.source)).midi, (await playback(source)).midi)
  const lower = await edit(source, 'transpose', end(0, '2'), { ...destination, semitones: -12 })
  assert.equal(lower.source, piano(music, ["r4 <c!  d?>4\\p( e2~", "e4) r4 f'4 g'4"]))
})

test('slurs follow pitched endpoints and hairpins can share those positions across a barline', async () => {
  const source = piano(['r4 c4\\p-. d2', 'e4 f4^"dolce (<)" r2'])
  const apply = async (s, operation) => operation === 'slur'
    ? (await edit(s, operation, end(2, '2'))).source
    : (await edit(s, operation, end(1, '2'), { index: 1 })).source
  const slur = await apply(source, 'slur')
  const crescendo = await apply(slur, 'crescendo')
  assert.equal(crescendo, piano(['r4 c4\\p-.(\\< d2', 'e4 f4^"dolce (<)")\\! r2']))
  const { svg } = (await engrave(crescendo)).pages[0]
  assert.match(svg, /data-role="slur"/)
  assert.match(svg, /data-role="hairpin"/)
  const decrescendo = await apply(crescendo, 'decrescendo')
  assert.equal(decrescendo, crescendo.replace('-.(\\<', '-.(\\>'))
  assert.equal(await apply(decrescendo, 'decrescendo'), slur)
  assert.equal(await apply(slur, 'slur'), source)
})

test('a closing dynamic ends a hairpin and both dynamics survive editing', async () => {
  const source = piano(['c4\\p d4 e4 f4\\ff'])
  const crescendo = await edit(source, 'crescendo', end(3))
  assert.equal(crescendo.source, piano(['c4\\p\\< d4 e4 f4\\ff']))
  assert.match((await engrave(crescendo.source)).pages[0].svg, /data-role="hairpin"/)
  const switched = await edit(crescendo.source, 'decrescendo', end(3))
  assert.equal(switched.source, piano(['c4\\p\\> d4 e4 f4\\ff']))
  assert.equal((await edit(switched.source, 'decrescendo', end(3))).source, source)
})

test('each staff links only its own slurs and hairpins including a dynamic endpoint across bars', async () => {
  const source = piano(['c4\\p(\\< d4 r2', 'e4 f4) g2\\ff'], ['r2 <a c>2(\\>', 'b4)\\! c4 r2'])
  const events = await listEvents(source)
  const [a, b] = events.filter(e => e.slurEnd || e.hairpinEnd)
  assert.equal(a.stream, 'upper')
  assert.deepEqual(a.slurEnd, end(1, '2'))
  assert.deepEqual(a.hairpinEnd, end(2, '2'))
  assert.equal(a.hairpinDirection, 'crescendo')
  assert.equal(b.stream, 'lower')
  assert.deepEqual(b.slurEnd, end(0, '2'))
  assert.deepEqual(b.hairpinEnd, end(0, '2'))
  assert.equal(b.hairpinDirection, 'decrescendo')
  const result = await edit(source, b.hairpinDirection, b.hairpinEnd, { stream: b.stream, bar: b.bar, index: b.index })
  assert.equal(result.source, source.replace('(\\>', '(').replace(')\\!', ')'))
  assert.ok((await engrave(result.source)).pages.length)
})

test('span lookup forgets open endpoints at unsupported bars or hidden events, independently by staff', async () => {
  for (const gap of [nested, 'c4\\rest d4 e2']) {
    const source = piano(['c1(\\<', gap, 'd1)\\!'], ['c1(\\>', 'd1', 'e1)\\!'])
    const spans = (await listEvents(source)).filter(e => e.slurEnd || e.hairpinEnd || e.hairpinDirection)
    assert.deepEqual(spans.map(e => e.stream), ['lower'])
    assert.deepEqual(spans[0].slurEnd, end(0, '3'))
    assert.deepEqual(spans[0].hairpinEnd, end(0, '3'))
  }
})

test('moveEnd shortens and extends the exact slur while preserving its direction and other markings', async () => {
  const source = piano(['c4^( d4 e4)-. f4', 'g4^"dolce" a4 b2'])
  const long = await edit(source, 'slur', end(2), { moveEnd: end(0, '2') })
  assert.equal(long.source, piano(['c4^( d4 e4-. f4', 'g4^"dolce") a4 b2']))
  assert.deepEqual((await listEvents(long.source))[0].slurEnd, end(0, '2'))
  assert.match((await engrave(long.source)).pages[0].svg, /data-role="slur"/)
  const short = await edit(long.source, 'slur', end(0, '2'), { moveEnd: end(1) })
  assert.equal(short.source, piano(['c4^( d4) e4-. f4', 'g4^"dolce" a4 b2']))
  assert.ok((await engrave(short.source)).pages.length)
  assert.equal((await edit(short.source, 'slur', end(1), { moveEnd: end(1) })).source, short.source)
})

test('moveEnd handles explicit and implicit hairpin stops without moving either dynamic', async () => {
  const source = piano(['c4\\ff\\> d4\\! e4 f4\\p'])
  const long = await edit(source, 'decrescendo', end(1), { moveEnd: end(3) })
  assert.equal(long.source, piano(['c4\\ff\\> d4 e4 f4\\p']))
  assert.deepEqual((await listEvents(long.source))[0].hairpinEnd, end(3))
  assert.match((await engrave(long.source)).pages[0].svg, /data-role="hairpin"/)
  const short = await edit(long.source, 'decrescendo', end(3), { moveEnd: end(1) })
  assert.equal(short.source, source)
  const mid = await edit(short.source, 'decrescendo', end(1), { moveEnd: end(2) })
  assert.equal(mid.source, piano(['c4\\ff\\> d4 e4\\! f4\\p']))
})

test('moving an endpoint to the neighboring hairpin keeps an explicit stop before the opener', async () => {
  const source = piano(['c4\\< d4\\! e4\\> f4\\!'])
  const longer = await edit(source, 'crescendo', end(1), { moveEnd: end(2) })
  assert.equal(longer.source, piano(['c4\\< d4 e4\\!\\> f4\\!']))
  const earlier = await edit(source, 'decrescendo', end(3), { index: 2, moveStart: end(1) })
  assert.equal(earlier.source, piano(['c4\\< d4\\!\\> e4 f4\\!']))
})

test('moveEnd refuses unpaired, mismatched and conflicting spans, dynamics, slurs on rests or another staff', async () => {
  for (const [music, operation, moveEnd, oldEnd = end(1)] of [
    ['c4 d4 e4 f4', 'slur', end(3)], ['c4( d4) e4( f4)', 'slur', end(2)],
    ['c4( d4) e4( f4)', 'slur', end(3)], ['c4( d4) e4 f4', 'slur', end(3), end(2)],
    ['c4( d4) e4 f4', 'slur', end(0)], ['c4( d4) e4 f4', 'slur', { ...end(2), stream: 'lower' }],
    ['c4( d4) r4 f4', 'slur', end(2)], ['c4\\< d4\\! e4 f4', 'decrescendo', end(3)],
    ['c4\\< d4\\! e4\\p f4', 'crescendo', end(3)], ['c4\\< d4\\ff e4 f4', 'crescendo', end(2)],
    ['c4\\< d4\\! e4\\> f4\\!', 'crescendo', end(3)],
  ]) await assert.rejects(edit(piano([music]), operation, oldEnd, { moveEnd }),
    e => ['invalid_edit', 'unsupported_edit'].includes(e.code))
})

test('moveStart extends a directed slur back across a meter change and returns focus to the new chord', async () => {
  const phrase = (first, second) => piano([first, second], ['R1', 'R2.'])
    .replace('\\upper.2 |', '\\time 3/4 \\upper.2 |').replace('\\lower.2 |', '\\time 3/4 \\lower.2 |')
  const source = phrase('c4 d4 <e g>2-.', 'a4\\p^( b4 c4)')
  const last = end(2, '2')
  const long = await edit(source, 'slur', last, { bar: '2', moveStart: end(2) })
  assert.equal(long.source, phrase('c4 d4 <e g>2-.^(', 'a4\\p b4 c4)'))
  assert.deepEqual(long.focus, { ...start, index: 2, head: 0 })
  assert.deepEqual((await listEvents(long.source))[2].slurEnd, last)
  assert.match((await engrave(long.source)).pages[0].svg, /data-role="slur"/)
  const short = await edit(long.source, 'slur', last, { index: 2, moveStart: { ...start, bar: '2' } })
  assert.equal(short.source, source)
  assert.deepEqual(short.focus, { ...start, bar: '2', head: 0 })
  assert.ok((await engrave(short.source)).pages.length)
  assert.equal((await edit(source, 'slur', last, { bar: '2', moveStart: end(0, '2') })).source, source)
})

test('moveStart preserves existing dynamics and the explicit or implicit end of each hairpin', async () => {
  for (const [operation, open, close] of [['crescendo', '\\<', '\\ff'], ['decrescendo', '\\>', '\\!']]) {
    const source = piano(['c4\\mp d4' + open + ' e4 f4' + close])
    const long = await edit(source, operation, end(3), { index: 1, moveStart: start })
    assert.equal(long.source, piano(['c4\\mp' + open + ' d4 e4 f4' + close]))
    assert.deepEqual((await listEvents(long.source))[0].hairpinEnd, end(3))
    assert.match((await engrave(long.source)).pages[0].svg, /data-role="hairpin"/)
    const short = await edit(long.source, operation, end(3), { moveStart: end(2) })
    assert.equal(short.source, piano(['c4\\mp d4 e4' + open + ' f4' + close]))
    assert.deepEqual(short.focus, { ...start, index: 2, head: 0 })
    assert.match((await engrave(short.source)).pages[0].svg, /data-role="hairpin"/)
  }
})

test('moveStart rejects both endpoints together, collisions, reversed order, wrong voices and non-note targets', async () => {
  for (const [music, operation, index, moveStart, more = {}] of [
    ['c4 d4 e4 f4', 'slur', 1, start], ['c4( d4) e4( f4)', 'slur', 2, start],
    ['c4( d4) e4( f4)', 'slur', 2, end(1)], ['c4( d4 e4 f4)', 'slur', 0, end(3)],
    ['c4( d4 e4 f4)', 'slur', 0, end(2), { moveEnd: end(3) }],
    ['c4( d4 e4 f4)', 'slur', 0, destination], ['c4( d4 e4 f4)', 'slur', 0, null],
    ['c4( d4 e4 f4)', 'slur', 0, end(0, '2')], ['c4( r4 e4 f4)', 'slur', 0, end(1)],
    ['c4 d4\\p\\< e4 f4\\!', 'crescendo', 1, start], ['c4 d4\\p e4\\< f4\\!', 'crescendo', 2, start],
    ['c4\\< d4\\! e4\\> f4\\!', 'decrescendo', 2, start],
    ['c4 d4\\< e4 f4\\!', 'decrescendo', 1, end(2)], ['c4 d4 e4 f4', 'clear', 1, start],
  ]) await assert.rejects(edit(piano([music, 'c1']), operation, end(3), { index, moveStart, ...more }),
    e => ['invalid_edit', 'unsupported_edit'].includes(e.code))
  const complex = piano(['c1', nested, 'a2( b2)'])
  await assert.rejects(edit(complex, 'slur', end(1, '3'), { bar: '3', moveStart: start }), /continuous passage/)
})

test('engraved /mN slots distinguish multiple symbols, including fingerings and trills with the same SVG role', async () => {
  const source = piano(['c4\\trill-2-.^"keep"^>\\p\\ff d4 e2'])
  const [event] = await listEvents(source)
  assert.deepEqual(event.postMarks, [{ kind: 'articulation', value: '\\trill' }, { kind: 'fingering', value: '2' },
    { kind: 'articulation', value: '-.' }, { kind: 'text', value: 'keep', direction: 'up' },
    { kind: 'articulation', value: '->' }, { kind: 'dynamic', value: 'p' }, { kind: 'dynamic', value: 'ff' }])
  const { anchors } = (await engrave(source)).pages[0]
  const marks = anchors.filter(a => a.a.startsWith('n:upper.1:0/m') && ['dynamic', 'articulation'].includes(a.role))
  assert.deepEqual(marks.map(a => a.a.split('/m')[1]).sort(), ['0', '1', '2', '4', '5', '6'])
  for (const { role, a } of marks) {
    const markIndex = Number(a.split('/m')[1])
    const action = { ...start, action: event.postMarks[markIndex]?.kind || role, markIndex, value: '' }
    if (!event.postMarks[markIndex]) {
      await assert.rejects(editScore(source, action), { code: 'invalid_edit' })
      continue
    }
    const result = await editScore(source, action)
    assert.equal(result.source, source.replace({ 0: '\\trill', 1: '-2', 2: '-.', 4: '^>', 5: '\\p', 6: '\\ff' }[markIndex], ''))
    assert.ok((await engrave(result.source)).pages.length)
  }
  const update = await editScore(source, { ...start, action: 'dynamic', markIndex: 6, value: 'mf' })
  assert.equal(update.source, source.replace('\\ff', '\\mf'))
  const move = await editScore(source, { ...start, action: 'articulation', markIndex: 4, to: { ...start, index: 1 } })
  assert.equal(move.source, source.replace('^>', '').replace('d4', 'd4^>'))
})

test('missing, mismatched or invalid mark addresses never fall back to another symbol', async () => {
  const trill = 'c4\\startTrillSpan-. d4\\stopTrillSpan e2'
  for (const music of ['c4\\trill-. d4 e2', 'c4->-. d4 e2', trill]) {
    await assert.rejects(editScore(piano([music]), { ...start, action: 'articulation', value: '' }), { code: 'unsupported_edit' })
  }
  const remove = { ...start, action: 'articulation', value: '' }
  await assert.rejects(editScore(piano([trill]), { ...remove, markIndex: 0 }), { code: 'invalid_edit' })
  const result = await editScore(piano([trill]), { ...remove, markIndex: 1 })
  assert.equal(result.source, piano([trill.replace('-.', '')]))
  assert.ok((await engrave(result.source)).pages.length)
  const source = piano(['c4\\p-. d4 e2'])
  for (const [action, markIndex] of [['dynamic', 1], ['articulation', 0], ['dynamic', -1], ['dynamic', null], ['dynamic', '0']]) {
    await assert.rejects(editScore(source, { ...start, action, markIndex, value: '' }), { code: 'invalid_edit' })
    await assert.rejects(editScore(source, { ...start, action, markIndex, to: { ...start, index: 1 } }), { code: 'invalid_edit' })
  }
})

test('fingering 0 through 5 is written, checked and engraved on a chord with independent dynamics and staccato', async () => {
  const source = piano(['<c e>4-.\\p d4 e2'])
  const action = { ...start, action: 'fingering' }
  let current = source
  for (const value of ['0', '1', '2', '3', '4', '5']) {
    current = (await editScore(current, { ...action, value })).source
    assert.equal(current, source.replace('>4-.', '>4-' + value + '-.'))
    const [event] = await listEvents(current)
    assert.equal(event.fingering, value)
    assert.equal(event.articulation, '-.')
    assert.equal(event.dynamic, 'p')
    assert.deepEqual(event.postMarks[0], { kind: 'fingering', value })
    const verdict = await check(current)
    assert.deepEqual(verdict.errors, [])
    assert.equal(verdict.engravable, true)
    const { anchors } = (await engrave(current)).pages[0]
    assert.ok(anchors.some(a => a.a === 'n:upper.1:0/m0' && a.role === 'articulation'))
  }
  assert.equal((await editScore(current, { ...action, value: '' })).source, source)
  for (const value of [0, 3, 5, '6', '00', '2-.', '^1', '1\\ff', null, undefined])
    await assert.rejects(editScore(source, { ...action, value }), { code: 'invalid_edit' })
})

test('fingerings and staccato resolve independently without an index and keep their original directions', async () => {
  const source = piano(['c4^0_.\\p d4-. e4_3 f4'])
  const finger = { ...start, action: 'fingering' }
  const staccato = { ...start, action: 'articulation' }
  const to = index => ({ ...start, index })
  const setFinger = await editScore(source, { ...finger, value: '2' })
  assert.equal(setFinger.source, source.replace('^0', '^2'))
  const setAccent = await editScore(source, { ...staccato, value: '->' })
  assert.equal(setAccent.source, source.replace('_.', '_>'))
  assert.equal((await editScore(source, { ...finger, value: '' })).source, source.replace('^0', ''))
  assert.equal((await editScore(source, { ...staccato, value: '' })).source, source.replace('_.', ''))
  const moved = await editScore(source, { ...finger, to: to(1) })
  assert.equal(moved.source, piano(['c4_.\\p d4^0-. e4_3 f4']))
  assert.deepEqual(moved.focus, { ...to(1), head: 0 })
  const both = await editScore(moved.source, { ...staccato, to: to(2) })
  assert.equal(both.source, piano(['c4\\p d4^0-. e4_._3 f4']))
  assert.ok((await engrave(both.source)).pages.length)
  await assert.rejects(editScore(source, { ...finger, to: to(2) }), /destination already has/)
  await assert.rejects(editScore(source, { ...staccato, to: to(1) }), /destination already has/)
  await assert.rejects(editScore(source, { ...finger, markIndex: 1, value: '' }), { code: 'invalid_edit' })
  await assert.rejects(editScore(source, { ...staccato, markIndex: 0, value: '' }), { code: 'invalid_edit' })
})

test('several fingerings require an exact /mN index and preserve neighbouring marks during edits and drag', async () => {
  const source = piano(['c4^1-.\\mp_2 d4-> e2'])
  const action = { ...start, action: 'fingering' }
  const to = { ...start, index: 1 }
  await assert.rejects(editScore(source, { ...action, value: '' }), { code: 'unsupported_edit' })
  await assert.rejects(editScore(source, { ...action, to }), { code: 'unsupported_edit' })
  const changed = await editScore(source, { ...action, markIndex: 3, value: '0' })
  assert.equal(changed.source, source.replace('_2', '_0'))
  const moved = await editScore(changed.source, { ...action, markIndex: 3, to })
  assert.equal(moved.source, piano(['c4^1-.\\mp d4_0-> e2']))
  assert.ok((await engrave(moved.source)).pages.length)
  const cleared = await editScore(source, { ...action, markIndex: 0, value: '' })
  assert.equal(cleared.source, source.replace('^1', ''))
})

test('markIndex agrees with the engraved slots even after ties, explicit beams and phrasing slurs', async () => {
  for (const [music, index] of [
    ['c4~^0-.\\p c4 d2', 0],
    ['c8[^0-.\\p d8] e2.', 0],
    ['c4\\(^0-.\\p d4\\) e2', 1],
  ]) {
    const source = piano([music])
    const [event] = await listEvents(source)
    const { anchors } = (await engrave(source)).pages[0]
    for (const [offset, [kind, token]] of [['fingering', '^0'], ['articulation', '-.'], ['dynamic', '\\p']].entries()) {
      const markIndex = index + offset
      const anchor = anchors.find(a => a.a === 'n:upper.1:0/m' + markIndex)
      assert.equal(anchor.role, kind === 'fingering' ? 'articulation' : kind)
      assert.equal(anchor.col, source.split('\n')[anchor.line - 1].indexOf(token))
      assert.equal(event.postMarks[markIndex].kind, kind)
      const result = await editScore(source, { ...start, action: kind, markIndex, value: '' })
      assert.equal(result.source, source.replace(token, ''))
      assert.ok((await engrave(result.source)).pages.length)
    }
  }
  const shared = piano(['c4\\(( d4) e2\\)'])
  const { anchors } = (await engrave(shared)).pages[0]
  assert.equal(anchors.filter(a => a.role === 'slur').length, 2)
  const [both] = await listEvents(shared)
  assert.deepEqual(both.slurEnd, { bar: '1', index: 1 })
  assert.deepEqual(both.phraseSlurEnd, { bar: '1', index: 2 })
})

test('drag a dynamic and a directed articulation between notes in one voice, in either source order', async () => {
  const music = ['c4\\mp^"keep ^>" d4 e2', '<e g>4^> f4 g2']
  const source = piano(music, music)
  const to = { ...start, bar: '2' }
  const dynamic = await editScore(source, { ...start, action: 'dynamic', to })
  assert.deepEqual(dynamic.focus, { ...to, head: 0 })
  assert.equal(dynamic.source, piano(['c4^"keep ^>" d4 e2', '<e g>4\\mp^> f4 g2'], music))
  const articulation = await editScore(dynamic.source, { ...to, action: 'articulation', to: start })
  assert.deepEqual(articulation.focus, { ...start, head: 0 })
  assert.equal(articulation.source, piano(['c4^>^"keep ^>" d4 e2', '<e g>4\\mp f4 g2'], music))
  assert.ok((await engrave(articulation.source)).pages.length)
  assert.equal((await editScore(source, { ...start, action: 'dynamic', to: start })).source, source)
  const named = await editScore(piano(['c4^\\staccato d4 e2']), { ...start, action: 'articulation', to: { ...start, index: 1 } })
  assert.equal(named.source, piano(['c4 d4^\\staccato e2']))
  assert.ok((await engrave(named.source)).pages.length)
})

test('drag refuses absent or conflicting markings, rests, other voices and hairpin interference', async () => {
  for (const [music, action, index = 0, to = { ...start, index: 1 }, value] of [
    ['c4 d4 e2', 'dynamic'], ['c4\\p d4\\f e2', 'dynamic'], ['c4-. d4-> e2', 'articulation'],
    ['c4-.-> d4 e2', 'articulation'], ['c4-. r4 e2', 'articulation'], ['c4-. d4 e2', 'articulation', 0, destination],
    ['c4\\p d4 e2', 'dynamic', 0, undefined, 'f'], ['c4\\< d4 e2\\f', 'dynamic', 2],
    ['c4\\< d4 e2\\f', 'dynamic', 2, start], ['c4\\< d4 e4\\! f4\\p', 'dynamic', 3],
  ]) await assert.rejects(editScore(piano([music]), { ...start, action, index, to, value }),
    e => ['invalid_edit', 'unsupported_edit'].includes(e.code))
})

test('clear retains rhythm, dynamics and text, removes paired slurs, ties and markings on the removed notes', async () => {
  const source = piano(['<c e>4-.\\mp( d4-2~ d4) e4^"keep"'])
  const result = await edit(source, 'clear', end(3), { head: 1 })
  assert.deepEqual(result.focus, { ...start, head: 0 })
  assert.equal(result.source, piano(['r4\\mp r4 r4 r4^"keep"']))
  assert.ok((await engrave(result.source)).pages.length)
})

test('copy carries closed spans, chords and rests across staves and fills the remaining space without overwriting music', async () => {
  const music = ["<c' e'>4\\p(\\< r4 g'2~", "g'4)\\! b'4 c''2"]
  const result = await edit(piano(music, ['r2 r2', 'r2 f2']), 'copy', end(0, '2'), { to: destination })
  assert.equal(result.source, piano(music, [music[0], "g'4)\\! r4 f2"]))
  assert.deepEqual(result.focus, { ...destination, head: 0 })
  assert.ok((await engrave(result.source)).pages.length)
  const source = piano(['a4 b4 c2', 'd4 r4 r2'])
  const pasted = await edit(source, 'copy', end(2), { index: 1, to: { ...start, bar: '2', index: 1 } })
  assert.equal(pasted.source, piano(['a4 b4 c2', 'd4 b4 c2']))
  assert.ok((await engrave(pasted.source)).pages.length)
})

test('copy refuses insufficient space, different beats, existing dynamics, clefs, ambiguous positions and open spans', async () => {
  const rejected = [
    ['c4 d4 e2', 'r4 f4 r2'], ['c4 d4 e2', 'r4 r4\\p r2'],
    ['c4 d4 e2', 'r4 \\clef treble r4 r2'], ['c4 d4 e2', 'r4 \\breathe r4 r2'],
    ['c4( d4 e2)', 'R1'], ['c4\\< d4 e2\\f', 'R1'], ['c4 d4~ d2', 'R1'],
  ]
  for (const [upper, lower] of rejected) {
    await assert.rejects(edit(piano([upper], [lower]), 'copy', end(1), { to: destination }), { code: 'unsupported_edit' })
  }
  const source = piano(['c4 d4 r2'])
  await assert.rejects(edit(source, 'copy', end(2), { index: 1, to: destination }), /same beat/)
  await assert.rejects(edit(source, 'copy', end(2), { to: { ...destination, index: 1000000000 } }), { code: 'invalid_edit' })
  await assert.rejects(edit(source, 'copy', end(2), { index: 2, to: { ...start, index: 2 } }), /unmarked rests/)
})

test('ranges never silently bridge unsupported bars, reverse endpoints or merge unrelated spans', async () => {
  const source = piano(['c4 d4 e4 f4', nested, 'a1'])
  for (const [operation, endpoint, extra] of [
    ['unknown', end(1)], ['slur', undefined], ['slur', end(0), { index: 1 }],
    ['clear', destination], ['transpose', end(2), { semitones: 3 }], ['transpose', end(0, '3'), { semitones: 1 }],
    ['copy', end(2)], ['clear', end(40)], ['slur', end(0)],
  ]) await assert.rejects(edit(source, operation, endpoint, extra), e => ['invalid_edit', 'unsupported_edit'].includes(e.code))
  await assert.rejects(edit(piano(['c4( d4) e4( f4)']), 'clear', end(2), { index: 1 }), /entire slur/)
  await assert.rejects(edit(piano(['c4~ c4 e4 f4']), 'transpose', end(2), { index: 1, semitones: 1 }), /entire tie/)
  await assert.rejects(edit(piano(['c4( d4 e4 f4)']), 'slur', end(2), { index: 1 }), /overlap/)
  await assert.rejects(edit(piano(['c4\\< d4 e4 f4\\!']), 'crescendo', end(2), { index: 1 }), /overlap/)
  await assert.rejects(edit(piano(['c4 d4\\p e4 f4']), 'decrescendo', end(3)), /overlap/)
})

test('copy carries manual beam groups and rejects a cut that would leave a single bracket', async () => {
  const notes = 'c8[ d8-. e8] f8\\noBeam r2'
  const source = piano([notes])
  const result = await edit(source, 'copy', end(3), { to: destination })
  assert.equal(result.source, piano([notes], [notes]))
  await engrave(result.source)
  await assert.rejects(edit(source, 'copy', end(1), { to: destination }), /entire manual beam/)
})

test('copy keeps breath marks, tremolo and playing lines, without overwriting an active pedal', async () => {
  const music = 'c4:32\\sustainOn \\breathe d4\\sustainOff \\caesura e2'
  const result = await edit(piano([music]), 'copy', end(1), { to: destination })
  assert.equal(result.source, piano([music], [music.replace(' e2', ' r2')]))
  assert.ok((await engrave(result.source)).pages.length)
  const source = piano(['c4 d4 e2'], ['c4\\sustainOn r4 r4 r4\\sustainOff'])
  await assert.rejects(edit(source, 'copy', end(2), { index: 1, to: { ...destination, index: 1 } }), /outside existing spans/)
})

test('grace groups follow the principal note when a phrase is transposed, copied or cleared', async () => {
  const music = "a4\\p\\grace{d'16 e'16}f'4 g'2"
  const source = piano([music])
  const up = await edit(source, 'transpose', end(2), { index: 1, semitones: 12 })
  assert.equal(up.source, piano([music.replace("d'16 e'16}f'4 g'2", "d''16 e''16}f''4 g''2")]))
  const clear = await edit(source, 'clear', end(1), { index: 1 })
  assert.equal(clear.source, piano(["a4\\p r4 g'2"]))
  const copy = await edit(source, 'copy', end(1), { to: destination })
  assert.equal(copy.source, piano([music], ["a4\\p \\grace{d'16 e'16}f'4 r2"]))
  for (const { source } of [up, clear, copy]) assert.ok((await engrave(source)).pages.length)
})
