'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const engine = require('../engine.cjs')
const { starter, templates } = require('../operations.cjs')
const { appendBar, editBars } = require('../append-bar.cjs')

const move = (source, action, bar, stream = 'melody') => editBars(source, { action, bar, stream })

for (const name of templates) {
  test('insert and duplicate across every staff are reversible in ' + name, async () => {
    const original = await starter('Frühling 🎻', name)
    const { streams, bars } = await engine.inspect(original)
    const stream = streams.at(-1)
    for (const action of ['insertBar', 'duplicateBar']) {
      const { source, focus } = await move(original, action, '1', stream)
      assert.deepEqual(focus, { stream, bar: '2', index: 0, head: 0 })
      const lines = source.split('\n')
      for (const id of streams) {
        const first = lines.find(line => line.startsWith(id + '.1 = '))
        const music = action === 'duplicateBar' ? first.slice(id.length + 2)
          : ' = ' + (first.includes('\\drummode') ? '\\drummode ' : '') + '{ R1 }'
        assert.ok(lines.includes(id + '.2' + music))
        assert.ok(source.includes('\\' + id + '.1 | \\' + id + '.2 |'))
      }
      const score = await engine.engrave(source)
      assert.equal(score.pages.flatMap(page => page.measures).length, bars + 1)
      assert.equal((await engine.playback(source)).bar_map.bars.length, bars + 1)
      const removed = await move(source, 'removeBar', '2', stream)
      assert.equal(removed.source, original)
      assert.deepEqual(removed.focus, { stream, bar: bars === 1 ? '1' : '2', index: 0, head: 0 })
    }
  })
}

test('renumbering and deletion preserve comments, annotations in music and original newlines', async () => {
  const original = (await starter('Lied 🎵', 'example'))
    .replace('upper.2 =', '% \\upper.3 | 🎻\n  upper.2  =')
    .replace("a,4 e4 <a c'>2 }", "a,4 e4 <a c'>2 } % lower.3 = { R1 }")
    .replace("d'4( f'8", "d'4(^\"upper.2 100%\" f'8")
    .replace('\\upper.2 |', '\\upper.2 | % \\upper.3 |\n ')
    .replaceAll('\n', '\r\n')
  await engine.inspect(original)
  const { source: duplicate } = await move(original, 'duplicateBar', '2', 'upper')
  assert.ok(duplicate.includes("upper.3  = { g'4( e'8 d'8 f'2) }"))
  assert.ok(duplicate.includes('  \\upper.3 |\r\n  \\upper.4 |'))
  assert.ok(duplicate.includes('upper.4 = { d\'4(^"upper.2 100%"'))
  assert.equal(duplicate.match(/% lower.3/g).length, 1)
  assert.equal(duplicate.match(/% \\upper.3/g).length, 2)
  assert.doesNotMatch(duplicate, /(?<!\r)\n/)
  assert.equal((await engine.inspect(duplicate)).bars, 5)
  const { source, focus } = await move(original, 'removeBar', '2', 'lower')
  assert.ok(source.includes('upper.2 = { d\'4(^"upper.2 100%"'))
  assert.ok(source.includes('% lower.3 = { R1 }'))
  assert.equal(source.match(/% \\upper.3/g).length, 2)
  assert.doesNotMatch(source, /(?<!\r)\n/)
  assert.equal(focus.bar, '2')
  assert.equal((await engine.inspect(source)).bars, 3)
})

test('insertion uses the meter at the selection, respects pickup and leaves later changes in place', async () => {
  const original = (await starter('Etüde'))
    .replace('melody.1 = { R1 }', 'melody.0 = { r4 }\nmelody.1 = { R1 }\nmelody.2 = { R2. }')
    .replace('\\melody.1 |', '\\partial 4 \\melody.0 | \\melody.1 | \\time 3/4 \\melody.2 |')
  await engine.inspect(original)
  for (const bar of ['0', '1', '2']) {
    const { source, focus } = await move(original, 'insertBar', bar)
    assert.equal(focus.bar, String(+bar + 1))
    assert.ok(source.includes('melody.' + focus.bar + ' = { ' + (bar === '2' ? 'R2.' : 'R1') + ' }'))
    assert.ok(source.includes('\\time 3/4 \\melody.' + (bar === '2' ? '2' : '3') + ' |'))
    assert.deepEqual((await engine.inspect(source)).barLabels, ['0', '1', '2', '3'])
  }
  for (const [action, bar] of [['removeBar', '2'], ['removeBar', '0'], ['duplicateBar', '0']])
    await assert.rejects(move(original, action, bar), { code: 'unsupported_edit' })
})

test('removing the first measure keeps the settings and renumbers two-digit labels exactly once', async () => {
  const labels = Array.from({ length: 10 }, (_, i) => i + 1)
  const original = (await starter('Étude'))
    .replace('melody.1 = { R1 }', labels.map(i => 'melody.' + i + " = { c'1^\"" + i + '" }').join('\n'))
    .replace('\\melody.1 |', labels.map(i => '\\melody.' + i + ' |').join(' '))
  const { source, focus } = await move(original, 'removeBar', '1')
  assert.equal(focus.bar, '1')
  assert.ok(source.includes('melody.1 = { c\'1^"2" }'))
  assert.ok(source.includes('melody.9 = { c\'1^"10" }'))
  assert.ok(source.includes('\\time 4/4 \\tempo 4 = 96'))
  assert.ok(source.includes('\\melody.9 | \\bar "|."'))
  assert.equal((await engine.inspect(source)).bars, 9)
  const inserted = await move(source, 'insertBar', '7')
  assert.ok(inserted.source.includes('melody.10 = { c\'1^"10" }'))
  assert.equal((await engine.inspect(inserted.source)).bars, 10)
})

test('do not silently retarget ties, slurs or hairpins when reshaping a score', async () => {
  const original = (await starter('Étude')).replace('\\melody.1 |', '\\melody.1 | \\melody.2 | \\melody.3 |')
  for (const [left, right] of [['~', ''], ['(', ')'], ['\\<', '\\!']]) {
    const source = original.replace('melody.1 = { R1 }',
      "melody.1 = { c'1" + left + " }\nmelody.2 = { c'1" + right + " }\nmelody.3 = { c'1 }")
    await engine.inspect(source)
    for (const [action, bar] of [['insertBar', '1'], ['duplicateBar', '1'], ['removeBar', '2']])
      await assert.rejects(move(source, action, bar), { code: 'unsupported_edit' })
    const after = await move(source, 'insertBar', '2')
    assert.equal((await engine.inspect(after.source)).bars, 4)
  }
})

test('unknown operations, invalid targets, deleting the only bar and non-linear assemblies are refused', async () => {
  const original = await starter('Song')
  for (const [action, bar, stream] of [['append', '1'], ['insertBar', 1], ['removeBar', '2'], ['duplicateBar', '1', 'wrong']])
    await assert.rejects(move(original, action, bar, stream), { code: 'invalid_edit' })
  await assert.rejects(move(original, 'removeBar', '1'), { code: 'unsupported_edit' })
  const repeat = original.replace('\\melody.1 |', '\\repeat volta 2 { \\melody.1 | }')
  await engine.inspect(repeat)
  await assert.rejects(move(repeat, 'duplicateBar', '1'), { code: 'unsupported_edit' })
  const controller = new AbortController()
  controller.abort()
  await assert.rejects(editBars(original, { action: 'insertBar', stream: 'melody', bar: '1' },
    { signal: controller.signal }), { name: 'AbortError' })
})

test('rehearsal marks stay on the original music when inserting or duplicating other measures', async () => {
  const { emptyScore } = require('../templates.cjs')
  const { listEvents } = require('../edit.cjs')
  const original = emptyScore('empty', 'A & B')
    .replace('melody.1 = { R1 }', "melody.1 = { c'1 }\nmelody.2 = { g'1 }")
    .replace('\\melody.1 |', '\\mark \\default \\melody.1 | \\sectionLabel "Refrain" \\melody.2 |')
  for (const action of ['insertBar', 'duplicateBar']) {
    const { source } = await move(original, action, '1')
    const notes = await listEvents(source)
    assert.equal(notes.length, 3)
    assert.equal(notes[0].rehearsal.automatic, true)
    assert.deepEqual(notes[1].rehearsal, { value: '' })
    assert.deepEqual(notes[2].rehearsal, { value: 'Refrain' })
    assert.deepEqual(notes[2].pitches, ["g'"])
    assert.deepEqual((await engine.check(source)).errors, [])
    assert.equal((await move(source, 'removeBar', '2')).source, original)
  }
  for (const bar of ['1', '2'])
    await assert.rejects(move(original, 'removeBar', bar), { code: 'unsupported_edit' })
})

test('internal double and final strokes stay with their original music across both staves', async () => {
  const { listEvents } = require('../edit.cjs')
  const piano = await starter('Form', 'example')
  for (const stroke of ['||', '|.']) {
    const original = piano.replaceAll(/\\(upper|lower)\.2 \|/g, '$& \\bar "' + stroke + '"')
    for (const action of ['insertBar', 'duplicateBar']) {
      for (const bar of ['1', '2', '3', '4']) {
        const { source, focus } = await move(original, action, bar, 'lower')
        const events = await listEvents(source)
        const marked = bar === '1' ? '3' : '2'
        for (const staff of ['upper', 'lower']) {
          const first = events.filter(e => e.stream === staff && e.index === 0)
          assert.deepEqual(first.filter(e => e.barline.value).map(e => [e.bar, e.barline.value]),
            [[marked, stroke], ['5', '|.']])
          assert.ok(source.includes('\\' + staff + '.' + marked + ' | \\bar "' + stroke + '"'))
        }
        assert.deepEqual((await engine.check(source)).errors, [])
        assert.equal((await move(source, 'removeBar', focus.bar, 'upper')).source, original)
      }
    }
    const before = await move(original, 'removeBar', '1', 'upper')
    const after = await move(original, 'removeBar', '3', 'lower')
    for (const staff of ['upper', 'lower']) {
      assert.ok(before.source.includes('\\' + staff + '.1 | \\bar "' + stroke + '"'))
      assert.ok(after.source.includes('\\' + staff + '.2 | \\bar "' + stroke + '" \\' + staff + '.3 |'))
    }
    await assert.rejects(move(original, 'removeBar', '2', 'lower'), { code: 'unsupported_edit' })
  }
})

test('insertion follows a commented barline and precedes changes for the next bar', async () => {
  const original = (await starter('Lied 🎵'))
    .replace('melody.1 = { R1 }', "melody.1 = { c'1 }\nmelody.2 = { g'2. }")
    .replace('\\melody.1 |', [
      '\\melody.1 | % 🎵 \\bar "|." \\melody.2 |', '  \\bar\t"||" % \\bar "||"',
      '  \\time 3/4 \\sectionLabel "B" \\melody.2 |',
    ].join('\n')).replaceAll('\n', '\r\n')
  const { source } = await move(original, 'insertBar', '1')
  assert.ok(source.includes('melody.2 = { R1 }'))
  assert.ok(source.includes('\\bar\t"||" % \\bar "||"\r\n  \\melody.2 |\r\n  \\time 3/4 \\sectionLabel "B" \\melody.3 |'))
  assert.ok(source.includes('% 🎵 \\bar "|." \\melody.2 |'))
  assert.equal((await engine.engrave(source)).pages[0].measures.length, 3)
  assert.equal((await move(source, 'removeBar', '2')).source, original)
  await assert.rejects(move(source, 'removeBar', '3'), { code: 'unsupported_edit' })
})

test('a closing double stays put while a final stroke follows the end of the piece', async () => {
  const original = (await starter('Form', 'example')).replaceAll(/\\(upper|lower)\.1 \|/g, '$& \\bar "||"')
  const double = original.replaceAll('\\bar "|."', '\\bar "||"')
  for (const base of [original, double]) {
    const appended = await appendBar(base, { action: 'append' })
    for (const staff of ['upper', 'lower']) {
      const next = '\\' + staff + '.5 |'
      const ending = base === double ? '\\bar "||" ' + next : next + ' \\bar "|."'
      assert.ok(appended.source.includes('\\' + staff + '.4 | ' + ending))
    }
    assert.equal((await engine.playback(appended.source)).bar_map.bars.length, 5)
    assert.equal((await move(appended.source, 'removeBar', '5', 'upper')).source, base)
    const duplicate = await move(base, 'duplicateBar', '4', 'lower')
    assert.equal((await move(duplicate.source, 'removeBar', '5', 'lower')).source, base)
  }
  const shorter = await move(original, 'removeBar', '4', 'upper')
  assert.ok(shorter.source.includes('\\upper.3 | \\bar "|."'))
  await assert.rejects(move(double, 'removeBar', '4', 'upper'), { code: 'unsupported_edit' })
})

test('ambiguous and conflicting barlines do not move or merge silently', async () => {
  const piano = await starter('Form', 'example')
  const marked = command => piano.replaceAll(/\\(upper|lower)\.3 \|/g, '$& ' + command)
  for (const stroke of ['||', '|.'])
    await assert.rejects(move(marked('\\bar "' + stroke + '"'), 'removeBar', '4', 'upper'),
      { code: 'unsupported_edit' })
  for (const source of [
    marked('\\bar "||" \\bar "|."'), marked('\\bar ":|."'), marked('\\mark \\default \\bar "||"'),
    piano.replace('\\upper.3 |', '\\upper.3 | \\bar "||"'),
    marked('\\bar "||"').replace('\\lower.3 | \\bar "||"', '\\lower.3 | \\bar "|."'),
    piano.replace('\\upper.3 |', '\\repeat volta 2 { \\upper.3 | }'),
    piano.replace("e'4\\p", "\\bar \"||\" e'4\\p"),
  ]) {
    for (const action of ['insertBar', 'duplicateBar', 'removeBar'])
      await assert.rejects(move(source, action, '1', 'upper'), { code: 'unsupported_edit' })
    await assert.rejects(appendBar(source, { action: 'append' }), { code: 'unsupported_edit' })
  }
})
