'use strict'

// Settings are small patches. The caller validates and engraves the result.
const { withEngine, parseJSON, EngineError } = require('./engine-process.cjs')
const { restFor } = require('./append-bar.cjs')

const credits = ['title', 'subtitle', 'poet', 'composer', 'opus']
const major = 'cf gf df af ef bf f c g d a e b fs cs'.split(' ')
const minor = 'af ef bf f c g d a e b fs cs gs ds as'.split(' ')
const validKey = (key, mode) => (mode === 'major' ? major : mode === 'minor' ? minor : []).includes(key)
const invalid = message => { throw new EngineError('invalid_edit', message) }
const unsupported = () => { throw new EngineError('unsupported_edit', 'Edit this setting in score.ly.') }

function header(source, mask, model, values, fields) {
  const headers = model.head.filter(item => item.head === '\\header')
  const blocks = [...mask.matchAll(/\\header\s*\{([^{}]*)\}/gd)]
  if (headers.length !== 1 || blocks.length !== 1) return
  const body = blocks[0][1]
  const offset = blocks[0].indices[1][0]
  const tagline = /\btagline\s*=\s*##f\b/.exec(body)
  for (const name of credits) {
    const items = headers[0].items.filter(item => item.type === 'assign' && item.name === name)
    if (!items.length && tagline) {
      const start = offset + tagline.index
      const indent = source.slice(source.lastIndexOf('\n', start) + 1, start)
      const separator = /^[ \t]*$/.test(indent) ? (source.includes('\r\n') ? '\r\n' : '\n') + indent : ' '
      values[name] = ''
      fields[name] = { start, end: start, prefix: name + ' = ', separator }
      continue
    }
    const match = new RegExp('\\b' + name + '\\s*=\\s*("[^"]*")', 'd').exec(body)
    if (items.length !== 1 || !match) continue
    const [start, end] = match.indices[1].map(n => n + offset)
    if (source.slice(start, end) !== items[0].value) continue
    try { values[name] = JSON.parse(items[0].value) } catch { continue }
    fields[name] = { start, end }
  }
}

// Assembly settings have no parser offsets. Accept one initial command per
// assembly, fully matched by the model; later changes stay in the source view.
function assemblies(model, mask, values, fields) {
  const remaining = new Set(model.streams)
  let pitched = 0
  const keys = [], times = [], tempos = []
  for (const node of model.tail) {
    if (node.type !== 'assign' || node.value.type !== 'seq') continue
    const { items } = node.value
    const refs = items.filter(item => item.type === 'bar_ref')
    const stream = refs[0]?.stream
    if (!remaining.delete(stream) || refs.length !== model.measures.length ||
        refs.some((ref, i) => ref.stream !== stream || ref.label !== model.measures[i].label)) return
    if (model.measures[0].bars[stream].mode !== 'drum') pitched++
    const initial = items.slice(0, items.indexOf(refs[0]))
    const key = initial.find(item => item.type === 'key')
    if (key && model.measures[0].bars[stream].mode !== 'drum') keys.push(key)
    const time = initial.find(item => item.type === 'time')
    if (time) times.push(time)
    const tempo = initial.find(item => item.type === 'tempo')
    if (tempo) tempos.push(tempo)
  }
  if (remaining.size) return

  const signatures = [...mask.matchAll(/\\key\s+([a-g][fs]?)\s+\\(major|minor)\b/gd)]
  if (pitched && keys.length === pitched && signatures.length === pitched &&
      mask.match(/\\key\b/g)?.length === pitched) {
    const [, key, mode] = signatures[0]
    if (validKey(key, mode) && signatures.every(m => m[1] === key && m[2] === mode) &&
        keys.every(k => k.mode === mode && k.tonic.step === key[0] &&
          k.tonic.alter === (key[1] === 's' ? 1 : key[1] === 'f' ? -1 : 0))) {
      values.key = key
      values.mode = mode
      fields.key = signatures.map(m => m.indices[1])
      fields.mode = signatures.map(m => m.indices[2])
    }
  }
  const meters = [...mask.matchAll(/\\time\s+(\d+\/\d+)\b/gd)]
  if (times.length && times.length === model.streams.length && meters.length === times.length &&
      mask.match(/\\time\b/g)?.length === times.length &&
      times.every(t => t.value === times[0].value) && meters.every(m => m[1] === times[0].value)) {
    values.meter = times[0].value
    fields.meter = meters.map(m => m.indices[1])
  }
  const tempo = /\\tempo\s+(?:"[^"]*"\s*)?4\s*=\s*(\d+)\b/d.exec(mask)
  if (tempo && tempos.length === 1 && mask.match(/\\tempo\b/g)?.length === 1 &&
      tempos[0].bpm?.length === 1 && tempos[0].bpm[0] === Number(tempo[1])) {
    values.tempo = tempos[0].bpm[0]
    fields.tempo = [tempo.indices[1]]
  }
}

// Preserve all bars, staff names and comments. Only replace unmarked,
// measure-long rests with exact, parser-confirmed token boundaries.
function emptyRests(source, model, positions) {
  if (model.measures[0]?.label !== '1') return
  const offsets = new Map(positions)
  const spans = []
  let at = 0, pos = 0
  for (const [i, measure] of model.measures.entries()) {
    for (const stream of model.streams) {
      const items = measure.bars[stream].items
      if (items.length !== 1 || items[0].type !== 'mrest' || items[0].post?.length) return
      const dur = items[0].dur
      const base = typeof dur.base === 'string' ? '\\' + dur.base : dur.base
      const token = 'R' + base + '.'.repeat(dur.dots || 0) + (dur.scale ? '*' + dur.scale.join('/') : '')
      const offset = offsets.get('/measures/' + i + '/bars/' + stream + '/items/0')
      // Native parser positions count Unicode code points, JS uses UTF-16.
      while (pos < offset && at < source.length) {
        at += source.codePointAt(at) > 0xffff ? 2 : 1
        pos++
      }
      if (pos !== offset || !source.startsWith(token, at) || !/\s|}/.test(source[at + token.length])) return
      spans.push([at, at + token.length])
    }
  }
  return spans
}

async function locate(source, signal) {
  const { model, positions } = await withEngine(signal, async ({ run }) =>
    parseJSON(await run(['score', 'parse', '--full'], Buffer.from(source))))
  // Keep the length and delimiters of string tokens, hiding any command-like
  // text inside comments or quotes from the source locators above.
  const mask = source.replace(/%[^\r\n]*|"(?:[^"\\\r\n]|\\[^\r\n])*"/g, token =>
    token[0] === '%' ? ' '.repeat(token.length) : '"' + ' '.repeat(token.length - 2) + '"')
  const values = Object.fromEntries(credits.map(name => [name, null]))
  Object.assign(values, { tempo: null, key: null, mode: null, meter: null })
  const fields = {}
  header(source, mask, model, values, fields)
  assemblies(model, mask, values, fields)
  if (values.meter && !/\\partial\b/.test(mask)) fields.rests = emptyRests(source, model, positions)
  values.meterEditable = !!fields.rests?.length
  return { values, fields }
}

async function readSettings(source, { signal } = {}) {
  return (await locate(source, signal)).values
}

async function editSettings(source, change, { signal } = {}) {
  if (change?.action !== 'settings') invalid('Expected a settings action.')
  const { values, fields } = await locate(source, signal)
  const patches = []
  const changed = name => Object.hasOwn(change, name) && change[name] !== values[name]
  const patch = (name, value) => {
    if (!fields[name]) unsupported()
    for (const [start, end] of fields[name]) patches.push({ start, end, value })
  }
  for (const name of credits) {
    if (!changed(name)) continue
    const value = change[name]
    if (typeof value !== 'string' || !value.isWellFormed() || /[\p{Cc}\u2028\u2029]/u.test(value))
      invalid('Enter a single line of plain text.')
    if (!fields[name]) unsupported()
    const { start, end, prefix = '', separator = '' } = fields[name]
    patches.push({ start, end, value: prefix + JSON.stringify(value) + separator })
  }
  if (changed('tempo')) {
    if (!Number.isSafeInteger(change.tempo) || change.tempo <= 0)
      invalid('Choose a positive whole number for the quarter-note tempo.')
    patch('tempo', String(change.tempo))
  }
  if (changed('key') || changed('mode')) {
    const key = changed('key') ? change.key : values.key
    const mode = changed('mode') ? change.mode : values.mode
    if (!validKey(key, mode)) invalid('Choose a major or minor key with up to seven accidentals.')
    if (changed('key')) patch('key', key)
    if (changed('mode')) patch('mode', mode)
  }
  if (changed('meter')) {
    if (typeof change.meter !== 'string' || !/^[1-9]\d{0,2}\/(?:1|2|4|8|16|32|64|128)$/.test(change.meter) ||
        Number.parseInt(change.meter, 10) > 256)
      invalid('Choose a supported time signature.')
    if (!values.meterEditable) unsupported()
    patch('meter', change.meter)
    patch('rests', restFor(change.meter))
  }
  patches.sort((a, b) => a.start - b.start)
  const chunks = []
  let pos = 0
  for (const { start, end, value } of patches) {
    if (start < pos) unsupported()
    chunks.push(source.slice(pos, start), value)
    pos = end
  }
  return { source: chunks.join('') + source.slice(pos), focus: null }
}

module.exports = { readSettings, editSettings, validKey }
