'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { spawnSync } = require('node:child_process')
const { emptyScore } = require('../templates.cjs')
const { createProject } = require('../project.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { check, engrave, exportScore, inspect } = require('../engine.cjs')
const { makeIndex } = require('../renderer/notation.js')

const symbol = value => '^\\markup { \\bold "' + value + '" }'
const C = symbol('Cmaj7'), D = symbol('Dm7'), G = symbol('G7')
const score = (...bars) => emptyScore('empty', 'Akkorde 🎵')
  .replace('melody.1 = { R1 }', bars.map((music, i) =>
    'melody.' + (i + 1) + ' = { ' + music + " } % c'1 " + C).join('\n'))
  .replace('\\melody.1 |', bars.map((_, i) => '\\melody.' + (i + 1) + ' |').join(' '))
  .replaceAll('\n', '\r\n')
const point = { stream: 'melody', bar: '1', index: 0, head: 0 }
const request = { ...point, action: 'harmony', split: true, offset: 128, value: 'Dm7' }
const split = (source, fields) => editScore(source, { ...request, ...fields })
const invalid = { code: 'invalid_edit' }
const protectedMusic = { code: 'unsupported_edit' }

async function verify(before, after, anchors) {
  assert.deepEqual((await check(after)).errors, [])
  assert.deepEqual(await exportScore(after, 'midi'), await exportScore(before, 'midi'))
  const layout = await engrave(after)
  const index = makeIndex({ ...layout, summary: await inspect(after) }, await listEvents(after))
  const labels = index.marks.flat().filter(m => m.role === 'harmony')
  assert.deepEqual(labels.map(m => [m.value, m.event.onset, m.anchor.a, m.editable]),
    anchors.map(([value, onset, id]) => [value, onset, 'n:melody.1:' + id + '/m0', true]))
  return layout.pages.flatMap(p => p.anchors.filter(a => a.role === 'tie').map(a => a.a))
}

test('a later chord changes neither the onset harmony nor the single sustained attack', async () => {
  for (const first of ['', C]) {
    const source = score("c'1" + first)
    const second = await split(source)
    assert.deepEqual(second.focus, { ...point, index: 1 })
    assert.equal(second.source, score("c'4~" + first + " c'2." + D))
    const labels = first ? [['Cmaj7', 0, 0]] : []
    labels.push(['Dm7', 128, 1])
    assert.deepEqual(await verify(source, second.source, labels), ['n:melody.1:0/t0'])
    const third = await split(second.source, { ...second.focus, value: 'G7' })
    assert.deepEqual(third.focus, { ...point, index: 2 })
    assert.equal(third.source, score("c'4~" + first + " c'4~" + D + " c'2" + G))
    labels.push(['G7', 256, 2])
    assert.deepEqual(await verify(source, third.source, labels), ['n:melody.1:0/t0', 'n:melody.1:1/t0'])
    const changed = await editScore(third.source, { ...second.focus, action: 'harmony', markIndex: 0, value: 'Bb' })
    assert.equal(changed.source, third.source.replace(D, symbol('Bb')))
  }
})

test('all chord heads keep sounding through an extra subdivision inside an existing tie', async () => {
  const triad = "<g'  c' ef'>"
  const source = score(triad + '2  ' + C + '~ ' + triad + '2')
  const result = await split(source, { head: 2, value: 'F♯7/A♯' })
  assert.deepEqual(result.focus, { ...point, index: 1 })
  assert.equal(result.source, score(triad + '4  ' + C + '~ ' + triad + '4~' + symbol('F#7/A#') + ' ' + triad + '2'))
  assert.deepEqual((await verify(source, result.source, [['Cmaj7', 0, 0], ['F#7/A#', 128, 1]])).sort(),
    [0, 1].flatMap(j => [0, 1, 2].map(h => 'n:melody.1:' + j + '/t' + h)))
})

test('rests become regular rests without ties, including scaled full measures and later offsets', async () => {
  for (const [music, result, meter] of [['R1', 'r4 r2.' + D], ['R1' + C, 'r4' + C + ' r2.' + D],
    ['R1*5/4', 'r4 r1' + D, '5/4'], ['r2' + C + "c'2", 'r4' + C + ' r4' + D + "c'2"]]) {
    const source = score(music).replace('4/4', meter || '4/4')
    const { source: after, focus } = await split(source)
    assert.deepEqual(focus, { ...point, index: 1 })
    assert.equal(after, score(result).replace('4/4', meter || '4/4'))
    assert.deepEqual(await verify(source, after, [
      ...(music.includes(C) ? [['Cmaj7', 0, 0]] : []), ['Dm7', 128, 1],
    ]), [])
  }
  const music = score("c'4 r2.  ")
  const result = await split(music, { index: 1 })
  assert.equal(result.source, score("c'4 r4 r2" + D + '  '))
  assert.deepEqual(await verify(music, result.source, [['Dm7', 256, 2]]), [])
})

test('a later harmony in the upper staff leaves the other hand and following attacks intact', async () => {
  const piano = emptyScore('piano', 'Duo').replace('upper.1 = { R1 }', "upper.1 = { c'4. d'8 f'2 }")
    .replace('lower.1 = { R1 }', 'lower.1 = { c2 <e g>2 }')
  const result = await split(piano, { stream: 'upper', offset: 96 })
  assert.equal(result.source, piano.replace("c'4.", "c'8.~ c'8." + D))
  assert.deepEqual(result.focus, { ...point, stream: 'upper', index: 1 })
  assert.deepEqual(await exportScore(result.source, 'midi'), await exportScore(piano, 'midi'))
})

test('an offset must explicitly split one event into two writable values', async () => {
  const source = score("c'1")
  for (const fields of [
    { split: false }, { split: undefined }, { split: 1 }, { offset: undefined }, { offset: 0 },
    { offset: -128 }, { offset: 512 }, { offset: 1024 }, { offset: 96 }, { offset: 1 }, { offset: '128' },
    { offset: 127.5 }, { offset: NaN }, { offset: null }, { markIndex: 0 }, { value: '' },
    { value: 'C" \\bold "D' }, { semitones: 2 }, { to: point }, { value: undefined, semitones: 1, markIndex: 0 },
  ]) await assert.rejects(split(source, fields), invalid)
  await assert.rejects(split(score("c'1" + C), { value: '', markIndex: 0 }), invalid)
  assert.equal((await split(source, { split: false, offset: 0 })).source, score("c'1" + D))
  assert.equal((await split(source, { offset: 64 })).source, score("c'8~ c'2.." + D))
})

test('a split cannot detach a mark, move an attack inside a span or change a partial tie', async () => {
  for (const [music, index = 0] of [
    ["c'1\\p"], ["c'1-."], ["c'!1"], ["c'1:8"], ["c'1^\"dolce\""], ["c'1" + C + G],
    ["c'1^\\markup {  \\bold \"C7\" }"], ['R1\\fermata'], ["<c'-1 e'>1"], ["<cs' df'>1"], ["<c' c'>1"],
    ["c'2^~ c'2"], ["c'2~ c'2\\p"], ["<c' e'~>2 <d' e'>2"], ["<c' e'~>2 <d' e'>2", 1],
    ["c'4( d'2 e'4)", 1], ["c'4\\< d'2 e'4\\!", 1], ["c'4\\sustainOn d'2 e'4\\sustainOff", 1],
    ["c'4\\startTrillSpan d'2 e'4\\stopTrillSpan", 1], ["c'4\\glissando d'2 e'4", 1],
    ["\\grace { d'16 } c'1"], ["\\tuplet 3/2 { c'2 d'2 e'2 }"], ["<< { c'1 } \\\\ { e'1 } >>"],
  ]) {
    const source = score(music)
    assert.deepEqual((await check(source)).errors, [], music)
    await assert.rejects(split(source, { index }), protectedMusic, music)
  }
})

test('lyrics, repeat jumps, shared staves and ties across a barline stay protected', async () => {
  const source = score("c'1", "d'1")
  const lyrics = await editScore(source, { ...point, action: 'lyrics', verse: 1, text: 'Gu-ten' })
  const repeated = await editScore(source, { ...point, action: 'repeat', end: '2', count: 2 })
  const shared = score("c'1")
    .replace('melody = {', "other.1 = { d'1 }\r\nmelody = {")
    .replace('\\score {', 'other = { \\clef treble \\key c \\major \\time 4/4 \\other.1 | \\bar "|." }\r\n\\score {')
    .replace('} \\melody\r\n', '} << \\new Voice \\melody \\new Voice \\other >>\r\n')
  for (const music of [lyrics.source, repeated.source, shared]) {
    assert.deepEqual((await check(music)).errors, [])
    await assert.rejects(split(music), protectedMusic)
  }
  for (const bar of ['1', '2']) await assert.rejects(split(score("c'1~", "c'1"), { bar }), protectedMusic)
  await assert.rejects(split(score("c'1\\glissando", "g'1"), { bar: '2' }), protectedMusic)
  await assert.rejects(split(score("c'1"), { voice: 2 }), protectedMusic)
})

test('CLI validates before saving, preserves the file on refusal and exports the new harmony', async t => {
  const dir = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-harmony-offset-')))
  t.after(() => fs.rm(dir, { recursive: true, force: true }))
  const source = score("c'1" + C)
  const doc = await createProject(path.join(dir, 'Harmony'), source)
  function run(args, success = true) {
    const child = spawnSync(process.execPath, [path.resolve(__dirname, '../ariolos'), '--json', ...args],
      { cwd: dir, timeout: 30000, encoding: 'utf8' })
    assert.ifError(child.error)
    assert.equal(child.status === 0, success, child.stderr + child.stdout)
    return JSON.parse(child.stdout)
  }
  const { hash } = run(['events', doc.path])
  const args = [doc.path, hash, JSON.stringify(request)]
  assert.equal(run(['edit', doc.path, hash, JSON.stringify({ ...request, split: false })], false).code, 'invalid_edit')
  const preview = run(['preview-edit', ...args])
  assert.equal(preview.source, score("c'4~" + C + " c'2." + D))
  assert.equal(await fs.readFile(doc.path, 'utf8'), source)
  const saved = run(['edit', ...args])
  assert.deepEqual(saved.focus, { ...point, index: 1 })
  assert.notEqual(saved.hash, hash)
  run(['edit', ...args], false)
  assert.equal(await fs.readFile(doc.path, 'utf8'), preview.source)
  const { path: svg } = run(['export', doc.path, '--svg'])
  assert.match(await fs.readFile(svg, 'utf8'), /data-a="n:melody\.1:1\/m0"/)
  const { path: pdf } = run(['export', doc.path, '--pdf'])
  assert.deepEqual(await fs.readFile(pdf), await exportScore(preview.source, 'pdf'))
  const { path: midi } = run(['export', doc.path, '--midi'])
  assert.deepEqual(await fs.readFile(midi), await exportScore(source, 'midi'))
})
