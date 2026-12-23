'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const path = require('node:path')
const fs = require('node:fs')
const engine = require('../engine.cjs')
const { withEngine } = require('../engine-process.cjs')
const { validatePages } = require('../engine-svg.cjs')

const piano = fs.readFileSync(path.join(__dirname, '../templates/score.ly'), 'utf8')

test('real score metadata, geometry, MIDI and playback map describe the same piano score', async () => {
  const valid = await engine.check(piano)
  assert.ok(valid.parsed && valid.engravable)
  assert.deepEqual(valid.errors, [])
  const meta = await engine.inspect(piano)
  assert.equal(meta.title, 'Piano')
  assert.equal(meta.bars, 4)
  assert.deepEqual(meta.barLabels, ['1', '2', '3', '4'])
  assert.deepEqual(meta.streams, ['upper', 'lower'])
  assert.equal(meta.parts[0].staves, 2)
  const { pages } = await engine.engrave(piano)
  assert.equal(pages[0].measures.length, 4)
  assert.ok(pages[0].anchors.some(a => a.role === 'note_head' && a.line > 0))
  const { midi, bar_map } = await engine.playback(piano)
  assert.equal(bar_map.bars.length, 4)
  assert.ok(bar_map.duration_seconds > 0)
  assert.equal(midi.toString('ascii', 0, 4), 'MThd')
  assert.deepEqual(midi, await engine.exportScore(piano, 'midi'))
  assert.deepEqual(await engine.inspect(piano, { verified: true }), meta)
})

test('one system with 30 staves fits on A2 in preview, SVG and PDF', async () => {
  const parts = Array.from({ length: 30 }, (_, i) =>
    'part' + String.fromCharCode(65 + Math.floor(i / 26), 65 + i % 26))
  const ensemble = [
    '\\version "2.26.0"', '\\language "english"', '\\header { title = "Ensemble" tagline = ##f }',
    ...parts.map(id => id + ".1 = { c'1 }"),
    ...parts.map(id => id + ' = { \\clef treble \\key c \\major \\time 4/4 \\' + id + '.1 | \\bar "|." }'),
    '\\score {', '  <<',
    ...parts.map(id => '    \\new Staff \\with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } \\' + id),
    '  >>', '  \\layout {}', '  \\midi {}', '}', '',
  ].join('\n')
  // PDF can be the first ever access to this score, before a preview exists.
  const pdf = await engine.exportScore(ensemble, 'pdf')
  const dimensions = /\/MediaBox\s*\[0 0 ([\d.]+) ([\d.]+)\]/.exec(pdf.toString('latin1'))
  assert.ok(Math.abs(Number(dimensions[1]) * 25.4 / 72 - 420) < 0.1)
  assert.ok(Math.abs(Number(dimensions[2]) * 25.4 / 72 - 594) < 0.1)
  const preview = await engine.engrave(ensemble)
  assert.equal(preview.display.paper, 'a2')
  assert.equal(preview.display.fit.fits, true)
  assert.deepEqual(preview.warnings, [])
  assert.equal(preview.pages.length, 1)
  const svg = await engine.exportScore(ensemble, 'svg')
  assert.match(svg.toString(), /width="420mm" height="594mm"/)
  assert.equal((await engine.engrave(piano)).display.paper, 'a4')
})

test('a compact export cannot change the next preview or reuse a full-score PDF layout', async () => {
  const source = require('../templates.cjs').emptyScore('orchestra', 'Pairs')
  const preview = await engine.engrave(source)
  const full = await engine.exportScore(source, 'pdf')
  const options = { combine: true, font: 'bravura' }
  const compact = await engine.exportScore(source, 'pdf', options)
  assert.notDeepEqual(compact, full)
  assert.deepEqual(await engine.exportScore(source, 'pdf', options), compact)
  const again = await engine.engrave(source)
  assert.equal(again.pages[0].svg, preview.pages[0].svg)
  assert.deepEqual(await engine.exportScore(source, 'pdf'), full)
})

test('bad bar is a normal negative check and blocks inspection, playback and export', async () => {
  const broken = piano.replace(/upper\.1 = .*/, "upper.1 = { e'4 }")
  const verdict = await engine.check(broken)
  assert.equal(verdict.engravable, false)
  assert.ok(verdict.errors.some(e => e.at === 'upper.1' && e.line > 0 && e.message))
  for (const fn of [engine.inspect, engine.engrave, engine.playback, src => engine.exportScore(src, 'pdf')]) {
    await assert.rejects(fn(broken), { code: 'invalid_score', details: verdict })
  }
})

test('native binary exports and round trips through strict import for MIDI, MusicXML and LilyPond', async () => {
  const pdf = await engine.exportScore(piano, 'pdf')
  assert.equal(pdf.toString('ascii', 0, 5), '%PDF-')
  const mscz = await engine.exportScore(piano, 'mscz')
  assert.equal(mscz.readUInt32LE(0), 0x04034b50)
  for (const format of ['midi', 'musicxml', 'ly']) {
    const bytes = format === 'ly' ? Buffer.from(piano) : await engine.exportScore(piano, format)
    let report
    const source = await engine.importScore(bytes, format, { onReport(r) { report = r } })
    assert.ok(Array.isArray(report.warnings) && Array.isArray(report.report))
    assert.equal(report.stats.bars, 4)
    assert.equal((await engine.inspect(source)).bars, 4)
  }
  const normalized = await engine.importScoreDetailed("{ c'4 d' e' f' }", 'ly')
  assert.ok(normalized.report.some(item => item.code.startsWith('ly.')))
  assert.ok((await engine.check(normalized.source)).engravable)
  await assert.rejects(engine.importScore('\\include "never.ly"', 'ly'), error =>
    error.code === 'import_refused' && error.details.refusals[0].code === 'include')
  await assert.rejects(engine.importScore(Buffer.from('not MIDI'), 'midi'), /MIDI|bad_file|midi_unreadable/i)
})

test('multi-page SVG exports scope glyph ids to pages and reject non-native active markup', async () => {
  const bars = Array.from({ length: 104 }, (_, i) => String(i + 1))
  const many = piano.replace(/upper\.1 = [\s\S]*?(?=\\score)/, () =>
    bars.map(n => 'upper.' + n + " = { c''4 d''4 e''4 f''4 }\nlower." + n + ' = { c1 }\n').join('\n') +
    ['upper', 'lower'].map(stream => '\n' + stream + ' = { \\clef ' + (stream === 'upper' ? 'treble' : 'bass') +
      ' \\key c \\major \\time 4/4 ' + bars.map(n => '\\' + stream + '.' + n + ' |').join(' ') + ' }\n').join('') + '\n')
  const svg = (await engine.exportScore(many, 'svg')).toString()
  assert.match(svg, /id="p1_/)
  const ids = [...svg.matchAll(/ id="([^"]+)"/g)].map(m => m[1])
  const unique = new Set(ids)
  assert.equal(unique.size, ids.length)
  for (const use of svg.matchAll(/ href="#([^"]+)"/g)) assert.ok(unique.has(use[1]))
  const { pages } = await engine.engrave(piano.replace('Piano"', '<script>&"'))
  assert.ok(!pages[0].svg.includes('<script>'))
  for (const injection of ['<script/>', '<use href="https://invalid"/>', '<g onclick="alert(1)"/>', '<g fill="url(x)"/>']) {
    assert.throws(() => validatePages([{ ...pages[0], svg: pages[0].svg.replace('</svg>', injection + '</svg>') }]),
      { code: 'engine_protocol' })
  }
})

test('enforce input types, limits, cancellation, private working directory and cleanup', async () => {
  await assert.rejects(engine.check('x'.repeat(engine.SOURCE_BYTES + 1)), { code: 'too_large' })
  await assert.rejects(engine.check('\uD800'), { code: 'invalid_source' })
  await assert.rejects(engine.importScore(Buffer.alloc(0), 'ly'), { code: 'empty' })
  await assert.rejects(engine.exportScore(piano, '--version'), { code: 'invalid_format' })
  await assert.rejects(engine.check(piano, { signal: AbortSignal.abort() }), { name: 'AbortError' })
  let dir
  const runNode = (code, options, signal) => withEngine(signal, async ({ cwd, run }) => {
    dir = cwd
    if (process.platform !== 'win32') assert.equal(fs.statSync(cwd).mode & 0o777, 0o700)
    return run(['-e', code], null, options, process.execPath)
  })
  const limited = await runNode('console.log(JSON.stringify(process.env))')
  assert.equal(JSON.parse(limited).HOME, dir)
  assert.equal(fs.existsSync(dir), false)
  await assert.rejects(runNode('process.stdout.write("long")', { max: 1 }), { code: 'output_limit' })
  assert.equal(fs.existsSync(dir), false)
  await assert.rejects(runNode('setInterval(()=>{},1000)', { timeout: 50 }), { code: 'timeout' })
  assert.equal(fs.existsSync(dir), false)
  const ctl = new AbortController()
  const timer = setTimeout(() => ctl.abort(), 50)
  try {
    await assert.rejects(runNode('setInterval(()=>{},1000)', {}, ctl.signal), { name: 'AbortError' })
    assert.equal(fs.existsSync(dir), false)
  } finally { clearTimeout(timer) }
})

test('WAV and MP3 contain actual rendered sound when the sound bank is present', async t => {
  for (const format of ['wav', 'mp3']) {
    await t.test(format, async t => {
      let bytes
      try { bytes = await engine.exportScore(piano, format) }
      catch (error) {
        if (error.code === 'soundfont_missing' && !process.env.ARIOLOS_HQ_SOUNDFONT) {
          return t.skip(error.message)
        }
        throw error
      }
      assert.ok(bytes.length > 10000)
      if (format === 'wav') {
        assert.equal(bytes.toString('ascii', 0, 4), 'RIFF')
        assert.equal(bytes.toString('ascii', 8, 12), 'WAVE')
        assert.equal(bytes.readUInt32LE(4) + 8, bytes.length)
        assert.ok(bytes.subarray(512).some(b => b !== 0))
      } else {
        assert.ok(bytes.toString('ascii', 0, 3) === 'ID3' || (bytes.readUInt16BE() & 0xffe0) === 0xffe0)
      }
    })
  }
})
