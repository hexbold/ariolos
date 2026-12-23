'use strict'

const { EngineError, withEngine, parseJSON } = require('./engine-process.cjs')
const { editScore, guardMusic, parse } = require('./edit.cjs')
const { projectPart } = require('./ensemble.cjs')
const { writtenPart, concertKey } = require('./written-part.cjs')
const { writtenInterval, usesWrittenPitch } = require('./renderer/written.js')

function unsafe() {
  throw new EngineError('unsupported_edit', 'Switch to concert pitch to edit this passage.')
}

// Read only complete definitions. Offsets in --slices are UTF-8 bytes,
// including when a title, a comment or a staff name contains an emoji.
async function definitions(source, stream, signal) {
  const bytes = Buffer.from(source)
  const { slices } = await withEngine(signal, async ({ run }) =>
    parseJSON(await run(['score', 'parse', '--slices'], bytes)))
  const bars = new Map()
  let previous = 0
  for (const slice of slices) {
    if (slice.stream !== stream) continue
    const { label, start, end } = slice
    if (!Number.isSafeInteger(start) || !Number.isSafeInteger(end) || start < previous ||
        end <= start || end > bytes.length || bars.has(label)) unsafe()
    const block = bytes.subarray(start, end)
    const text = block.toString('utf8')
    const prefix = stream + '.' + label
    if (!text.startsWith(prefix) || !/^\s*=/.test(text.slice(prefix.length)) || !text.endsWith('}')) unsafe()
    bars.set(label, { start, end, block })
    previous = end
  }
  if (!bars.size) unsafe()
  return { bytes, bars }
}

// Never let a display transposition change the score. Replace only affected
// definitions; the concert part must project back to the same written music.
async function editWritten(source, request, signal) {
  const { part: id, written, ...change } = request
  if (!writtenInterval(written) || !usesWrittenPitch(change) ||
      (!['batchPitches','batchArticulation'].includes(change.action) && change.stream !== id))
    throw new EngineError('invalid_edit', 'Choose a written part transposition.')
  // Whole definitions are written back below. A tempo on another staff
  // may be visible here, but it must never enter those definitions.
  const { editSource: concert, part } = await projectPart(source, id, { signal })
  if (part.kind !== 'staff' || part.streams.length !== 1) unsafe()
  const displayed = await writtenPart(concert, written, { signal })
  if (change.action === 'keyChange') {
    // Key changes are shared by all pitched staves in the score.
    if (!change.remove) change.key = concertKey(change.key, written)
    const result = await editScore(source, change, { signal })
    const next = await projectPart(result.source, id, { signal })
    await writtenPart(next.editSource, written, { signal })
    return result
  }

  const result = await editScore(displayed, change, { signal })
  const recovered = await writtenPart(result.source, written, { signal, inverse: true })
  const [whole, before, after, converted, snapshot] = await Promise.all([
    definitions(source, id, signal), definitions(displayed, id, signal),
    definitions(result.source, id, signal), definitions(recovered, id, signal), parse(source, signal),
  ])
  const count = whole.bars.size
  if ([before, after, converted].some(data => data.bars.size !== count)) unsafe()
  const chunks = []
  let at = 0
  for (const [label, original] of whole.bars) {
    const old = before.bars.get(label), next = after.bars.get(label), out = converted.bars.get(label)
    if (!old || !next || !out) unsafe()
    if (old.block.equals(next.block)) continue
    chunks.push(whole.bytes.subarray(at, original.start), out.block)
    at = original.end
  }
  chunks.push(whole.bytes.subarray(at))
  const candidate = Buffer.concat(chunks).toString('utf8')
  const projection = await projectPart(candidate, id, { signal })
  if (await writtenPart(projection.editSource, written, { signal }) !== result.source) unsafe()
  return guardMusic({ source, ...snapshot }, change, { ...result, source: candidate }, signal)
}

module.exports = { editWritten }
