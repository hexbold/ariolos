'use strict'

const { linearAssemblies } = require('./assembly.cjs')
const { repeatLocations } = require('./repeats.cjs')

function writtenAssemblies(snapshot) {
  const { assemblies = linearAssemblies(snapshot) } = snapshot
  return assemblies ?? repeatAssemblies(snapshot)
}

// Keep each written bar once, in print order. Only use this view for
// settings which persist across the written measures, including both endings.
function repeatAssemblies(snapshot) {
  const { source, model, locations } = snapshot
  if (!model.tail.some(row => row.value?.items?.some(item => item.type === 'repeat'))) return null
  let staff
  try { ({ staff } = repeatLocations(snapshot)) } catch (error) {
    if (error.code === 'unsupported_edit') return null
    throw error
  }
  // The repeat parser has checked every wrapper. Mask those spans, keeping offsets.
  // An insertion at a frame's end goes before its reference, inside the ending.
  const chunks = []
  let at = 0
  for (const part of staff.values()) {
    for (const repeat of part.repeats) {
      for (const [start, end] of repeat.spans) {
        if (start < at || end < start || end > source.length) return null
        chunks.push(source.slice(at, start), ' '.repeat(end - start))
        at = end
      }
    }
  }
  chunks.push(source.slice(at))
  const tail = model.tail.map(row => {
    if (row.type !== 'assign' || row.value?.type !== 'seq') return row
    const items = row.value.items.flatMap(item => item.type === 'repeat'
      ? [...item.music.items, ...(item.alternatives || []).flatMap(ending => ending.items)]
      : [item])
    return { ...row, value: { ...row.value, items } }
  })
  return linearAssemblies({ source: chunks.join(''), model: { ...model, tail }, locations })
}

module.exports = { repeatAssemblies, writtenAssemblies }
