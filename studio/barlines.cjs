'use strict'

const { EngineError } = require('./engine-process.cjs')
const { focusAt } = require('./assembly.cjs')
const { writtenAssemblies } = require('./repeat-assemblies.cjs')
const { repeatLocations } = require('./repeats.cjs')

// A plain barline is the assembly's existing bar check. Repeat signs
// belong to a repeat structure and have no independent visual setting.
const values = new Set(['', '||', '|.'])

// The parser does not locate assembly commands. Search only up to the next
// reference or closing brace, skipping quoted labels and comments.
function boundary(source, at, limit, items) {
  const commands = items.filter(item => item.type === 'barline')
  if (commands.length > 1) return
  const tokens = /%[^\r\n]*|"(?:\\[^\r\n]|[^"\\\r\n])*"|\\bar\b\s*"(\|\||\|\.)"(?=\s|[\\%}]|$)|\\bar\b|[{}"]/dg
  let site, closed = false
  for (const token of source.slice(at, limit).matchAll(tokens)) {
    const [text, value] = token
    if (text.startsWith('%') || (text.startsWith('"') && text.length > 1)) continue
    if (text === '}') { closed = true; break }
    if (!value || site || commands[0]?.value !== value) return
    const start = at + token.index
    site = { value, at, start, end: start + text.length, argument: at + token.indices[1][0] }
  }
  if (closed !== (limit === undefined) || !!site !== !!commands.length) return
  return site || { value: '', at }
}

function insideBar(item) {
  return item.type === 'barline' || item.kind === 'barline' || item.items?.some(insideBar)
}

function locate(context) {
  const { source, model } = context
  const assemblies = writtenAssemblies(context)
  const result = new Map()
  if (!assemblies) return result
  // Never place a barline before a repeat sign or across an ending seam. Only
  // the final ending has a normal exit, outside both closing braces.
  const blocked = new Set(), exits = new Map()
  if (model.tail.some(row => row.value?.items?.some(item => item.type === 'repeat'))) {
    let staff
    try { ({ staff } = repeatLocations(context)) } catch (error) {
      if (error.code === 'unsupported_edit') return result
      throw error
    }
    for (const [stream, part] of staff) for (const repeat of part.repeats) {
      blocked.add(repeat.start - 1)
      for (const first of repeat.endings) blocked.add(first - 1)
      if (repeat.endings.length < 2) blocked.add(repeat.end)
      else exits.set(stream + '.' + repeat.end, repeat.spans.at(-1))
    }
  }
  // A non-final barline belongs to the following row's prefix. The
  // final bar has no following row, so read its native sequence tail.
  const endings = new Map()
  for (const node of model.tail) {
    if (node.type !== 'assign' || node.value?.type !== 'seq') continue
    const { items } = node.value
    const last = items.findLastIndex(item => item.type === 'barcheck' || item.type === 'repeat')
    const tail = items[last]
    const ref = tail?.type === 'repeat'
      ? (tail.alternatives?.at(-1) || tail.music).items.findLast(item => item.type === 'bar_ref')
      : items[last - 1]
    if (ref?.type !== 'bar_ref' || ref.label !== model.measures.at(-1).label || endings.has(ref.stream)) return result
    endings.set(ref.stream, items.slice(last + 1))
  }
  for (const stream of model.streams) {
    const rows = assemblies.get(stream)
    if (!endings.has(stream) || rows?.length !== model.measures.length || rows[0].items.some(insideBar)) return result
  }
  const ref = /\\([A-Za-z]+)\.(\d+)\s*\|/y
  for (const [i, measure] of model.measures.entries()) {
    if (blocked.has(i)) continue
    const sites = []
    for (const stream of model.streams) {
      const rows = assemblies.get(stream), next = rows[i + 1]
      if (measure.bars[stream].items.some(insideBar)) break
      ref.lastIndex = rows[i].end
      const token = ref.exec(source)
      if (!token || token[1] !== stream || token[2] !== measure.label ||
          (next && (next.start !== ref.lastIndex || next.end < next.start))) break
      const exit = exits.get(stream + '.' + i)
      if (exit && (exit[0] < ref.lastIndex || (next && exit[1] > next.end) ||
          source.slice(ref.lastIndex, exit[0]).replace(/%[^\r\n]*/g, '').trim())) break
      const site = boundary(source, exit?.[1] ?? ref.lastIndex, next?.end, next?.items ?? endings.get(stream))
      if (!site || (sites.length && site.value !== sites[0].value)) break
      sites.push(site)
    }
    if (sites.length === model.streams.length) result.set(measure.label, sites)
  }
  return result
}

function barlineMap(context) {
  const result = new Map()
  for (const [bar, [site]] of locate(context)) result.set(bar, { value: site.value })
  return result
}

function editBarline(context) {
  const { source, model, change } = context
  if (change?.action !== 'barline' || !values.has(change.value) || change.remove !== undefined)
    throw new EngineError('invalid_edit', 'Choose a single, double or final barline.')
  const focus = focusAt(model, change)
  const sites = locate(context).get(change.bar)
  if (!sites) throw new EngineError('unsupported_edit', 'Edit this barline in score.ly.')
  const { value } = change
  if (value === sites[0].value) return { source, focus }
  const chunks = []
  let pos = 0
  for (const site of sites.sort((a, b) => a.at - b.at)) {
    if (!site.value) {
      chunks.push(source.slice(pos, site.at), ' \\bar "' + value + '"')
      pos = site.at
    } else if (value) {
      chunks.push(source.slice(pos, site.argument), value)
      pos = site.argument + site.value.length
    } else {
      // Remove only the one space inserted after the check or final brace. Preserve
      // line breaks, comments and separators belonging to later changes.
      const space = site.start === site.at + 1 && source[site.at] === ' '
      chunks.push(source.slice(pos, site.start - Number(space)))
      pos = site.end
    }
  }
  chunks.push(source.slice(pos))
  return { source: chunks.join(''), focus }
}

module.exports = { barlineMap, editBarline }
