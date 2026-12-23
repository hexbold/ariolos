'use strict'

const { EngineError } = require('./engine-process.cjs')
const { timed } = require('./rhythm.cjs')

// parse --full locates bar contents, not assembly instructions. Match those in
// source order against the parsed sequence. Offsets are UTF-16 indices.
function linearAssemblies({ source, model, locations }) {
  const { streams, measures, tail } = model
  if (!measures.length || !streams.length || !locations?.size) return null
  if (measures.some(m => streams.some(s => !m.bars?.[s]?.items?.length))) return null
  let last = -1
  const prefix = '/measures/' + (measures.length - 1) + '/bars/'
  for (const [pointer, { at }] of locations) {
    if (pointer.startsWith(prefix) && Number.isSafeInteger(at)) last = Math.max(last, at)
  }
  if (last < 0 || last >= source.length) return null

  // Neither a title, a tempo label nor a comment can supply a reference,
  // a command or a brace. Reject an unterminated or multiline quote.
  const mask = source.slice(last).replace(/%[^\r\n]*|"(?:\\[^\r\n]|[^"\\\r\n])*"/g,
    token => ' '.repeat(token.length))
  if (mask.includes('"')) return null
  const opening = /(?<![A-Za-z0-9_\\])([A-Za-z][A-Za-z0-9_]*)\s*=\s*\{/g
  const result = new Map()
  for (const assignment of tail) {
    if (assignment.type !== 'assign' || assignment.value?.type !== 'seq') continue
    const header = opening.exec(mask)
    if (header?.[1] !== assignment.name) return null
    const begin = opening.lastIndex, stop = mask.indexOf('}', begin)
    if (stop < 0) return null
    const body = mask.slice(begin, stop)
    if (body.includes('{')) return null
    opening.lastIndex = stop + 1
    const rows = matchBars(body, last + begin, assignment.value.items, measures)
    if (!rows || !streams.includes(rows.stream) || result.has(rows.stream)) return null
    result.set(rows.stream, rows.bars)
  }
  return result.size === streams.length ? result : null
}

function matchBars(body, offset, sequence, measures) {
  const bars = []
  const tokens = /\\([A-Za-z]+)\.(\d+)|\\(key|clef|tempo|time|partial|mark|sectionLabel)\b|\|/g
  let stream, start = offset, items = []
  for (let i = 0; i < sequence.length; i++) {
    const item = sequence[i]
    if (item.type === 'bar_ref') {
      const ref = tokens.exec(body)
      stream ??= item.stream
      if (!ref || ref[1] !== stream || item.stream !== stream || ref[2] !== item.label ||
          measures[bars.length]?.label !== item.label || sequence[++i]?.type !== 'barcheck') return
      const after = tokens.lastIndex, check = tokens.exec(body)
      if (check?.[0] !== '|' || body.slice(after, check.index).trim()) return
      bars.push({ items, start, end: offset + ref.index })
      items = []
      start = offset + tokens.lastIndex
    } else {
      const kind = item.type === 'verbatim' ? item.kind : item.type
      if (['key', 'clef', 'tempo', 'time', 'partial', 'mark', 'section_label'].includes(kind)) {
        const command = tokens.exec(body)
        if (command?.[3] !== (kind === 'section_label' ? 'sectionLabel' : kind)) return
        items.push({ ...item, at: offset + command.index })
      } else if (['comment', 'barline', 'ottava'].includes(kind)) items.push(item)
      else return
    }
  }
  if (bars.length !== measures.length || tokens.exec(body) ||
      items.some(item => !['comment', 'barline'].includes(item.type))) return
  return { stream, bars }
}

// An assembly setting applies from the barline. Keep the actual selection,
// including its global index across simultaneous voices and tuplets.
function focusAt(model, { stream, bar, index, head = 0 }) {
  const invalid = () => { throw new EngineError('invalid_edit', 'Choose an event in the current score.') }
  const measure = model.measures.find(m => m.label === bar)
  if (!measure || !model.streams.includes(stream) || !Number.isSafeInteger(index) || index < 0 ||
      !Number.isSafeInteger(head) || head < 0) invalid()
  let n = 0
  function find(items) {
    for (const item of items) {
      if (timed.has(item.type) && n++ === index) return item
      if (item.items && item.type !== 'grace') {
        const found = find(item.items)
        if (found) return found
      }
    }
  }
  const event = find(measure.bars?.[stream]?.items || [])
  if (!event || event.type === 'skip' || head >= (event.notes?.length ?? 1)) invalid()
  return { stream, bar, index, head }
}

// A named Voice used by Lyrics can still reference exactly one assembly.
function staffReference(music) {
  if (music?.type === 'ref') return music.name
  const voice = music?.type === 'sim' && music.items.length === 1 ? music.items[0] : music
  if (!voice) return
  if (voice.type === 'context' && voice.context === 'Voice' && voice.music?.type === 'ref')
    return voice.music.name
}

module.exports = { linearAssemblies, focusAt, staffReference }
