'use strict'

const { createHash } = require('node:crypto')
const { MiB, EngineError, parseJSON, withEngine } = require('./engine-process.cjs')
const { validatePages, svgDocument } = require('./engine-svg.cjs')
const { renderAudio } = require('./engine-audio.cjs')

const SOURCE_BYTES = 4 * MiB
const IMPORT_BYTES = 64 * MiB
const PAPERS = Object.freeze(['a4', 'a3', 'a2', 'b4', 'letter', 'legal', 'tabloid'])
const OUTPUT_FORMATS = Object.freeze(['pdf', 'svg', 'midi', 'musicxml', 'mscz', 'wav', 'mp3'])
const INPUT_FORMATS = Object.freeze(['midi', 'musicxml', 'ly'])

function sourceBytes(source) {
  if (typeof source !== 'string' || !source.isWellFormed()) throw new EngineError('invalid_source', 'Expected UTF-8 LilyPond text.')
  if (Buffer.byteLength(source) > SOURCE_BYTES) throw new EngineError('too_large', 'The score is larger than 4 MiB.')
  return Buffer.from(source)
}

function protocol(ok, what) {
  if (!ok) throw new EngineError('engine_protocol', 'Unexpected ' + what + ' from the Ariolos engine.')
}

async function verdict({ run }, input) {
  const result = parseJSON(await run(['score', 'check', '--ly'], input))
  protocol(typeof result?.parsed === 'boolean' && typeof result.engravable === 'boolean'
    && Array.isArray(result.errors) && Array.isArray(result.warnings), 'score check')
  return result
}

async function check(source, { signal } = {}) {
  const input = sourceBytes(source)
  return withEngine(signal, ctx => verdict(ctx, input))
}

async function validate(ctx, input) {
  const result = await verdict(ctx, input)
  if (!result.parsed || !result.engravable || result.errors.length) {
    const issue = result.errors[0]
    const location = [issue?.line && 'Line ' + issue.line, issue?.at].filter(Boolean).join(', ')
    throw new EngineError('invalid_score', (location ? location + ': ' : '') +
      (issue?.message || 'The score could not be engraved.'), result)
  }
  return result
}

function title(model) {
  const raw = model.head?.find(item => item.head === '\\header')?.items?.find(item => item.name === 'title')?.value
  return typeof raw === 'string' ? raw.replace(/^"|"$/g, '').replace(/\\(["\\])/g, '$1') : ''
}

// One edit asks for the model and the part list of the same text several times.
// Keep the replies for the last two texts, as bytes, so that each caller gets
// objects of its own. Nothing is written to disk.
const replies = new Map()

async function read(ctx, option, input) {
  const kept = replies.get(option) ?? []
  replies.set(option, kept)
  for (;;) {
    ctx.signal?.throwIfAborted()
    const known = kept.find(entry => entry.engine === ctx.engine && entry.input.equals(input))
    if (known) {
      // Another caller may have stopped its own request. Then ask again.
      try { return parseJSON(await known.reply) } catch { continue }
    }
    const entry = { engine: ctx.engine, input, reply: ctx.run(['score', 'parse', option], input) }
    kept.unshift(entry)
    kept.length = Math.min(kept.length, 2)
    try { return parseJSON(await entry.reply) }
    catch (error) {
      if (kept.includes(entry)) kept.splice(kept.indexOf(entry), 1)
      throw error
    }
  }
}

// The score model with the source offset of each event.
async function parseScore(source, { signal } = {}) {
  const input = sourceBytes(source)
  return withEngine(signal, ctx => read(ctx, '--full', input))
}

// Reuse only the dimensions chosen for the latest score.
let latestLayout

function layoutKey(ctx, input, { font = 'emmentaler', combine = false, paper = '', landscape = false } = {}) {
  return [ctx.engine, font, combine, paper, landscape, createHash('sha256').update(input).digest('hex')].join(':')
}

async function scoreParts(ctx, input) {
  const { parts } = await read(ctx, '--parts', input)
  protocol(Array.isArray(parts) && parts.every(p => Number.isInteger(p?.staves) && p.staves > 0), 'score parts')
  return parts
}

// Only a caller that checks this exact text itself, and drops every result if
// the check fails, may pass verified. All others validate here by default.
async function inspect(source, { signal, verified } = {}) {
  const input = sourceBytes(source)
  return withEngine(signal, async ctx => {
    const [{ warnings }, { model }, parts] = await guarded(ctx, input, verified,
      read(ctx, '--full', input), scoreParts(ctx, input))
    protocol(Array.isArray(model?.measures) && Array.isArray(model.streams), 'score metadata')
    return {
      title: title(model), bars: model.measures.length, barLabels: model.measures.map(bar => bar.label),
      parts, streams: model.streams, warnings,
    }
  })
}

// Do some reading work on a score and return its result if the gate accepts it.
async function accept(source, work, { signal } = {}) {
  const input = sourceBytes(source)
  return withEngine(signal, async ctx => (await guarded(ctx, input, false, work()))[1])
}

function initialDisplay(parts) {
  // Give orchestral systems enough room on the first pass. The native fitter
  // still decides the final spacing from the actual notes and markings.
  const staves = parts.reduce((total, part) => total + part.staves, 0)
  const paper = staves > 22 ? 'a2' : staves > 14 ? 'a3' : 'a4'
  return { paper, staff_space_mm: staves >= 28 ? 1.45 : 1.75, fit: true }
}

// Run engine calls side by side and wait for all of them before their working
// folder goes away. The first failure in the order of the list wins.
async function together(...jobs) {
  const results = await Promise.allSettled(jobs)
  const failed = results.find(result => result.status === 'rejected')
  if (failed) throw failed.reason
  return results.map(result => result.value)
}

// Check a score while the work on it is already under way. If the gate refuses
// the score, its message wins and everything else in this folder stops.
async function guarded(ctx, input, verified, ...jobs) {
  const gate = verified === true ? { warnings: [] } : validate(ctx, input)
  if (verified !== true) gate.catch(ctx.stop)
  return together(gate, ...jobs)
}

// Listing the parts takes as long as engraving. Count the staves in the text and
// start with that. A wrong count only costs a second engraving.
function likelyParts(input) {
  return [{ staves: input.toString().match(/\\new (?:Drum)?Staff\b/g)?.length ?? 1 }]
}

// Without a paper of the user's choice, the number of staves chooses one.
function firstDisplay(parts, { combine, paper, landscape }) {
  return { ...(paper ? { paper, staff_space_mm: 1.75, fit: true } : initialDisplay(parts)),
    ...(landscape && { landscape }), ...(combine && { combine: {} }) }
}

async function pages(ctx, input, style = {}, key = layoutKey(ctx, input, style)) {
  const cached = latestLayout?.key === key ? latestLayout : null
  const font = style.font ?? 'emmentaler'
  async function render(display) {
    const args = ['score', 'engrave', '--ly', '--font', font, '--display', JSON.stringify(display)]
    const result = parseJSON(await ctx.run(args, input, { timeout: 120_000 }))
    protocol(result?.display?.paper === display.paper && !result.display.landscape === !display.landscape && Number.isFinite(result.display.staff_space_mm)
      && Array.isArray(result.warnings), 'score layout')
    return result
  }
  let start = cached?.display ?? firstDisplay(likelyParts(input), style), result
  if (cached) result = await render(start)
  else {
    const early = render(start)
    const [parts] = await Promise.allSettled([scoreParts(ctx, input), early])
    if (parts.reason) throw parts.reason
    const exact = firstDisplay(parts.value, style)
    result = await (JSON.stringify(exact) === JSON.stringify(start) ? early : render(start = exact))
  }
  const advice = result.warnings.find(w => w.code === 'layout.larger_paper')
  if (advice && !style.paper && start.paper !== 'a2') {
    const paper = start.paper === 'a4' && advice.at === 'a3' ? 'a3' : 'a2'
    result = await render({ ...start, paper })
  }
  validatePages(result.pages)
  const { paper, staff_space_mm } = result.display
  const display = { ...start, paper, staff_space_mm }
  latestLayout = { key, display }
  return { result, display }
}

// PDF alone does not report inadequate page sizes. Use the same fit as SVG, and
// draw the PDF meanwhile at the size a score of this many staves nearly always gets.
async function pdf(ctx, input, style) {
  const draw = display => ctx.run(['score', 'pdf', '--ly', '--font', style.font, '--display', JSON.stringify(display)],
    input, { timeout: 120_000 })
  const key = layoutKey(ctx, input, style)
  if (latestLayout?.key === key) return draw(latestLayout.display)
  const start = firstDisplay(likelyParts(input), style)
  const early = draw(start)
  const [layout] = await Promise.allSettled([pages(ctx, input, style, key), early])
  if (layout.reason) throw layout.reason
  const { display } = layout.value
  return JSON.stringify(display) === JSON.stringify(start) ? early : draw(display)
}

async function engrave(source, { signal, verified } = {}) {
  const input = sourceBytes(source)
  return withEngine(signal, async ctx => {
    const [, { result }] = await guarded(ctx, input, verified, pages(ctx, input))
    return result
  })
}

// The pages exactly as PDF and SVG export draw them, for the print preview.
async function printPages(source, { signal, ...style } = {}) {
  checkPaper(style)
  const input = sourceBytes(source)
  return withEngine(signal, async ctx => {
    const [, { result, display }] = await guarded(ctx, input, false, pages(ctx, input, style))
    return {
      pages: result.pages.map(({ svg, width_mm, height_mm }) => ({ svg, width_mm, height_mm })),
      paper: display.paper, landscape: display.landscape === true, staff_space_mm: display.staff_space_mm,
      fits: result.display.fit?.fits !== false,
      larger: result.warnings.find(w => w.code === 'layout.larger_paper')?.at ?? null,
    }
  })
}

async function playback(source, { signal, verified } = {}) {
  const input = sourceBytes(source)
  return withEngine(signal, async ctx => {
    const [, reply] = await guarded(ctx, input, verified,
      ctx.run(['score', 'midi', '--ly', '--json'], input))
    const { midi, bar_map } = parseJSON(reply)
    protocol(typeof midi === 'string' && Array.isArray(bar_map?.bars), 'MIDI playback map')
    return { midi: signature(Buffer.from(midi, 'base64'), 'MThd', 'MIDI'), bar_map }
  })
}

function signature(buffer, magic, name) {
  protocol(buffer.subarray(0, magic.length).toString('latin1') === magic, name)
  return buffer
}

async function scoreMidi(ctx, input) {
  const data = await ctx.run(['score', 'midi', '--ly'], input, { timeout: 120_000 })
  return signature(data, 'MThd', 'MIDI')
}

// Keep the exact MIDI given to the synthesizer alongside the audio.
async function renderTake(source, format = 'wav', { signal } = {}) {
  if (format !== 'wav' && format !== 'mp3') throw new EngineError('invalid_format', 'Expected wav or mp3.')
  const input = sourceBytes(source)
  return withEngine(signal, async ctx => {
    await validate(ctx, input)
    const midi = await scoreMidi(ctx, input)
    return { midi, audio: await renderAudio(ctx, midi, format) }
  })
}

function checkPaper({ paper, landscape }) {
  if (paper !== undefined && !PAPERS.includes(paper)) throw new EngineError('invalid_paper', 'Choose paper ' + PAPERS.join(', ') + '.')
  if (landscape !== undefined && typeof landscape !== 'boolean') throw new EngineError('invalid_paper', 'Choose upright or landscape pages.')
}

async function exportScore(source, format, { signal, font = 'emmentaler', combine = false, paper, landscape } = {}) {
  checkPaper({ paper, landscape })
  if (!OUTPUT_FORMATS.includes(format)) throw new EngineError('invalid_format', 'Expected ' + OUTPUT_FORMATS.join(', ') + '.')
  if (format === 'wav' || format === 'mp3') return (await renderTake(source, format, { signal })).audio
  const input = sourceBytes(source)
  return withEngine(signal, async ctx => {
    const score = (...args) => ctx.run(['score', ...args], input, { timeout: 120_000 })
    async function write() {
      switch (format) {
        case 'pdf': return signature(await pdf(ctx, input, { font, combine, paper, landscape }), '%PDF-', 'PDF')
        case 'svg': return svgDocument((await pages(ctx, input, { font, combine, paper, landscape })).result.pages)
        case 'mscz': return signature(await score('mscz', '--ly'), 'PK\x03\x04', 'MuseScore file')
        case 'musicxml': {
          const { musicxml } = parseJSON(await score('musicxml', '--ly'))
          protocol(typeof musicxml === 'string' && musicxml.includes('<score-partwise'), 'MusicXML')
          return Buffer.from(musicxml)
        }
        case 'midi': return scoreMidi(ctx, input)
      }
    }
    return (await guarded(ctx, input, false, write()))[1]
  })
}

async function importScoreDetailed(bytes, format, { signal } = {}) {
  if (format === 'mid') format = 'midi'
  if (format === 'xml' || format === 'mxl') format = 'musicxml'
  if (!INPUT_FORMATS.includes(format)) throw new EngineError('invalid_format', 'Expected MIDI, MusicXML or LilyPond.')
  if (format === 'ly' && typeof bytes === 'string') bytes = sourceBytes(bytes)
  if (!(bytes instanceof Uint8Array)) throw new EngineError('bad_file', 'Expected file bytes.')
  const limit = format === 'ly' ? SOURCE_BYTES : IMPORT_BYTES
  if (bytes.length > limit) throw new EngineError('too_large', 'Input exceeds ' + (limit / MiB) + ' MiB.')
  if (!bytes.length) throw new EngineError('empty', 'The imported file is empty.')
  return withEngine(signal, async ctx => {
    async function read(kind, data) {
      const result = parseJSON(await ctx.run(['score', 'import', '--' + kind], data))
      protocol(typeof result?.text === 'string' && Array.isArray(result.report), 'import report')
      return result
    }
    const result = await read(format, bytes)
    // MIDI and MusicXML import write barwise LilyPond. The LilyPond importer turns
    // it into strict assemblies and verifies notation and sound. Keep both reports.
    const normalized = format === 'ly' ? result : await read('ly', sourceBytes(result.text))
    const steps = normalized === result ? [result] : [result, normalized]
    const { warnings } = await validate(ctx, sourceBytes(normalized.text))
    return {
      source: normalized.text, report: steps.flatMap(step => step.report),
      warnings: [...steps.flatMap(step => step.warnings || []), ...warnings],
      stats: result.stats, title: result.title, parts: result.parts,
    }
  })
}

async function importScore(bytes, format, options = {}) {
  const { source, ...details } = await importScoreDetailed(bytes, format, options)
  if (options.onReport) await options.onReport(details)
  else if (details.report.length || details.warnings.length) {
    const codes = [...details.report, ...details.warnings].map(w => w.code || 'warning')
    process.emitWarning('Import adjustments: ' + [...new Set(codes)].join(', ') +
      '. Use importScoreDetailed for the full report.', { code: 'ARIOLOS_IMPORT' })
  }
  return source
}

module.exports = {
  check, accept, inspect, parseScore, engrave, printPages, playback, exportScore, renderTake, importScore, importScoreDetailed,
  EngineError, SOURCE_BYTES, IMPORT_BYTES, OUTPUT_FORMATS, INPUT_FORMATS, PAPERS,
}
