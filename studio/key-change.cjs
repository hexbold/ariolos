'use strict'

const { EngineError } = require('./engine-process.cjs')
const { focusAt, linearAssemblies } = require('./assembly.cjs')
const { writtenAssemblies } = require('./repeat-assemblies.cjs')
const { validKey } = require('./score-settings.cjs')
const { fixedPitch } = require('./interval.cjs')

function invalid(message) { throw new EngineError('invalid_edit', message) }
function unsupported() { throw new EngineError('unsupported_edit', 'Edit this key change in score.ly.') }

// Keep the boundaries of both arguments. A spelling or mode change must
// leave whitespace, comments, tempo labels and neighbouring clefs intact.
function readKey(source, row, command) {
  const { at, mode, tonic } = command
  if (!Number.isSafeInteger(at) || at < row.start || at >= row.end) return
  const token = /\\key\s+([a-g][fs]?)\s*\\(major|minor)(?=\s|\\|%|$)/dy
  token.lastIndex = at
  const match = token.exec(source)
  if (!match || token.lastIndex > row.end || match[2] !== mode) return
  const key = match[1]
  if (!validKey(key, mode) || tonic.step !== key[0] ||
      tonic.alter !== (key[1] === 's' ? 1 : key[1] === 'f' ? -1 : 0)) return
  return { key, mode, at, end: token.lastIndex, keySpan: match.indices[1], modeSpan: match.indices[2] }
}

// A local key belongs to all pitched staves together. Multiple or different
// signatures at one boundary may encode independent parts. Do not merge them.
function locate(context) {
  const { source, model } = context
  const assemblies = writtenAssemblies(context)
  if (!assemblies) return
  const rows = new Map()
  for (const [i, measure] of model.measures.entries()) {
    const points = [], signatures = []
    for (const stream of model.streams) {
      const row = assemblies.get(stream)?.[i]
      if (!row || !source.startsWith('\\' + stream + '.' + measure.label, row.end)) return
      const keys = row.items.filter(item => item.type === 'key')
      if (measure.bars[stream].mode === 'drum') {
        if (keys.length) return
        continue
      }
      points.push(row.end)
      if (keys.length > 1) return
      if (!keys.length) continue
      const key = readKey(source, row, keys[0])
      if (!key || (signatures.length && (signatures[0].key !== key.key || signatures[0].mode !== key.mode))) return
      signatures.push(key)
    }
    if (!points.length || ((!i || signatures.length) && signatures.length !== points.length)) return
    rows.set(measure.label, { points, signatures })
  }
  return rows
}

// Include the initial key and only explicit changes thereafter. An empty
// map indicates there is no safe, common major/minor sequence for editing.
function keyChanges(context) {
  const result = new Map()
  for (const [label, { signatures }] of locate(context) || []) {
    if (!signatures.length) continue
    const { key, mode } = signatures[0]
    result.set(label, { key, mode })
  }
  return result
}

// For a written part every explicit tonic must move, including a repeated
// signature at a later boundary. Return only spans verified by readKey.
function keySignatures(context) {
  const rows = locate(context)
  if (!rows) return null
  return Array.from(rows.values()).flatMap(row => row.signatures)
}

// Use the original key at each boundary. After a modulation the signature
// to restore is the last one inside the range, not necessarily its first.
function transposeKeyPatches({ source, model, locations }, first, last, interval) {
  if (!Number.isSafeInteger(first) || !Number.isSafeInteger(last) ||
      first < 0 || last < first || last >= model.measures.length) invalid('Choose a block of consecutive bars.')
  const { steps, semitones } = interval || {}
  if (!Number.isSafeInteger(steps) || Math.abs(steps) > 14 || !Number.isSafeInteger(semitones) ||
      Math.abs(semitones) > 24 || steps * semitones < 0) invalid('Choose an interval of up to two octaves.')

  // A full score needs no added boundary commands: each written key changes once
  // in place, also in repeats. Partial ranges would need restores at every jump.
  const score = { source, model, locations }
  const whole = first === 0 && last === model.measures.length - 1
  const assemblies = whole ? writtenAssemblies(score) : linearAssemblies(score)
  const located = assemblies && locate({ ...score, assemblies })
  if (located?.size !== model.measures.length || model.streams.some(stream => {
    const drum = model.measures[0].bars[stream].mode === 'drum'
    return model.measures.some(m => (m.bars[stream].mode === 'drum') !== drum)
  })) unsupported()
  const rows = [...located.values()]
  // An extra key inside a definition or voice can change the inherited
  // signature. Only accept commands accounted for by the written assemblies.
  const verified = new Set(rows.flatMap(row => row.signatures.map(s => s.at)))
  for (const token of source.matchAll(/%[^\r\n]*|"(?:\\[^\r\n]|[^"\\\r\n])*"|\\key\b/g)) {
    if (token[0] === '\\key' && !verified.delete(token.index)) unsupported()
  }
  if (verified.size) unsupported()

  const patches = []
  function insert(row, key, mode) {
    for (const start of row.points)
      patches.push({ start, end: start, text: '\\key ' + key + ' \\' + mode + ' ' })
  }
  let active, target
  for (let i = 0; i <= last; i++) {
    const row = rows[i]
    active = row.signatures[0] ?? active
    if (i < first || (i > first && !row.signatures.length)) continue
    const { key, mode } = active
    const alter = key[1] === 's' ? 1 : key[1] === 'f' ? -1 : 0
    target = fixedPitch({ step: key[0], alter }, interval)
    if (!validKey(target, mode)) invalid('Choose a major or minor key with up to seven accidentals.')
    if (target === key) continue
    if (!row.signatures.length) insert(row, target, mode)
    else for (const { keySpan: [start, end] } of row.signatures) patches.push({ start, end, text: target })
  }
  const after = rows[last + 1]
  if (after && !after.signatures.length && target !== active.key) insert(after, active.key, active.mode)
  return patches
}

function editKeyChange(context) {
  const { source, model, change } = context
  if (change?.action !== 'keyChange' || ![undefined, true, false].includes(change.remove))
    invalid('Choose a key change.')
  const { key, mode, remove, bar } = change
  const focus = focusAt(model, change)
  if (remove ? key !== undefined || mode !== undefined : !validKey(key, mode))
    invalid('Choose a major or minor key with up to seven accidentals.')
  const row = locate(context)?.get(bar)
  if (!row) unsupported()
  const patches = []
  if (remove) {
    if (model.measures[0].label === bar) invalid('The initial key cannot be removed.')
    if (!row.signatures.length) invalid('This measure has no key change.')
    for (const { at, end } of row.signatures)
      patches.push([at, end + (source[end] === ' ' ? 1 : 0), ''])
  } else if (row.signatures.length) {
    for (const { keySpan, modeSpan } of row.signatures)
      patches.push([...keySpan, key], [...modeSpan, mode])
  } else {
    for (const at of row.points) patches.push([at, at, '\\key ' + key + ' \\' + mode + ' '])
  }
  // Assembly order need not match stream order. Apply disjoint changes
  // against one snapshot without rebuilding any measure definitions.
  const chunks = []
  let pos = 0
  for (const [start, end, text] of patches.sort((a, b) => a[0] - b[0])) {
    if (start < pos) unsupported()
    chunks.push(source.slice(pos, start), text)
    pos = end
  }
  return { source: chunks.join('') + source.slice(pos), focus }
}

module.exports = { keyChanges, keySignatures, transposeKeyPatches, editKeyChange }
