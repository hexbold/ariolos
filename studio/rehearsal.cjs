'use strict'

const { EngineError } = require('./engine-process.cjs')
const { focusAt } = require('./assembly.cjs')
const { writtenAssemblies } = require('./repeat-assemblies.cjs')

function invalid(message = 'Choose a short rehearsal label of up to 40 characters.') {
  throw new EngineError('invalid_edit', message)
}

function valid(value) {
  return typeof value === 'string' && value.length <= 80 && value.isWellFormed() &&
    !/[\p{Cc}\p{Bidi_Control}\u2028\u2029\u200b\ufeff]/u.test(value) &&
    /[^\s\p{Default_Ignorable_Code_Point}]/u.test(value) && Array.from(value).length <= 40
}

// Automatic rehearsal letters and explicit section labels share a printed
// anchor. Keep the two source forms distinct and let Ariolos number letters.
function isMark(item) {
  return item.type === 'mark' || item.kind === 'mark' || item.kind === 'section_label'
}

function insideBar(item) {
  return isMark(item) || item.items?.some(insideBar)
}

function read(source, row, command) {
  const { at } = command
  if (!Number.isSafeInteger(at) || at < row.start || at >= row.end) return
  const token = /\\(mark|sectionLabel)([ \t\r\n]*)(\\default|"(?:\\["\\]|[^"\\\r\n])*")(?=\s|\\|%|$)/y
  token.lastIndex = at
  const match = token.exec(source)
  if (!match || token.lastIndex > row.end) return
  const [, name, gap, argument] = match
  const span = { at, gap, end: token.lastIndex }
  if (name === 'mark') {
    if (command.type !== 'mark' || command.value !== 'default' || argument !== '\\default') return
    return { ...span, info: { value: '', automatic: true } }
  }
  // The parser normalizes the separating whitespace in a verbatim command.
  if (command.kind !== 'section_label' || command.lily !== '\\sectionLabel' + (gap ? ' ' : '') + argument) return
  let value
  try { value = JSON.parse(argument) } catch { return }
  if (valid(value)) return { ...span, info: { value } }
}

function locate(context) {
  const { source, model } = context
  const assemblies = writtenAssemblies(context)
  if (!assemblies) return
  const first = model.streams[0]
  const result = new Map()
  for (const [i, measure] of model.measures.entries()) {
    for (const stream of model.streams) {
      const row = assemblies.get(stream)?.[i]
      if (!row || !source.startsWith('\\' + stream + '.' + measure.label, row.end) ||
          measure.bars[stream].items.some(insideBar) || (stream !== first && row.items.some(isMark))) return
    }
    const row = assemblies.get(first)[i]
    const commands = row.items.filter(isMark)
    if (commands.length > 1) return
    // At the opening bar the order is time, tempo, mark, partial, reference.
    const partial = row.items.find(item => item.type === 'partial')
    if (i && partial) return
    if (commands.length) {
      const mark = read(source, row, commands[0])
      if (!mark || (partial && mark.end > partial.at)) return
      result.set(measure.label, mark)
    } else {
      const at = partial ? partial.at : row.end
      if (!Number.isSafeInteger(at) || at < row.start || at > row.end ||
          (partial && !source.startsWith('\\partial', at))) return
      result.set(measure.label, { info: { value: '' }, at, end: at })
    }
  }
  return result
}

function rehearsalMap(context, spans) {
  const result = new Map()
  for (const [bar, { info, at, end }] of locate(context) || []) {
    result.set(bar, info)
    if (at !== end) spans?.set(bar, { start: at, end })
  }
  return result
}

// Drop one separator only. Leave comments, indentation and line ends intact.
function removal(source, { at, end }) {
  const after = source[end] === ' '
  const before = !after && source[at - 1] === ' ' && /\S/.test(source[at - 2]) && /[\r\n]/.test(source[end])
  return { start: at - Number(before), end: end + Number(after), text: '' }
}

const moveFields = new Set(['action', 'stream', 'bar', 'index', 'head', 'to', 'exchange'])

function moveRehearsal(context) {
  const { source, model, change } = context
  const { stream, bar, to, exchange = false } = change
  if (!to || typeof to !== 'object' || Array.isArray(to) || Object.keys(to).length !== 1 ||
      typeof to.bar !== 'string' || to.bar === bar || !model.measures.some(m => m.label === to.bar) ||
      typeof exchange !== 'boolean' || Object.keys(change).some(field => !moveFields.has(field)))
    invalid('Choose a different destination bar for this rehearsal mark.')
  focusAt(model, change)
  const focus = focusAt(model, { stream, bar: to.bar, index: 0 })
  const signs = locate(context)
  const origin = signs?.get(bar), target = signs?.get(to.bar)
  if (!origin || !target) throw new EngineError('unsupported_edit', 'Edit this rehearsal mark in score.ly.')
  if (origin.at === origin.end) invalid('This measure has no rehearsal mark.')
  const occupied = target.at !== target.end
  if (exchange && !occupied) invalid('Choose two existing rehearsal marks to exchange.')
  if (!exchange && occupied) throw new EngineError('unsupported_edit', 'The destination already has a rehearsal mark.')
  // Two automatic signs both have an empty source value, even if Ariolos
  // prints different letters. Exchanging them would only change spacing.
  if (exchange && origin.info.value === target.info.value)
    invalid('Choose two different rehearsal marks to exchange.')

  // Both spans belong to the unmodified written score. Copy the actual
  // commands, not the printed letter, so automatic numbering remains native.
  const token = mark => source.slice(mark.at, mark.end)
  const patches = [
    exchange ? { start: origin.at, end: origin.end, text: token(target) } : removal(source, origin),
    { start: target.at, end: target.end, text: token(origin) + (exchange ? '' : ' ') },
  ]
  return { source: require('./edit.cjs').patchRange(source, patches), focus }
}

function editRehearsal(context) {
  const { source, model, change } = context
  if (change?.action !== 'rehearsal') invalid()
  if (Object.hasOwn(change, 'to') || Object.hasOwn(change, 'exchange')) return moveRehearsal(context)
  const { value, automatic = false } = change
  if (typeof automatic !== 'boolean' || change.remove !== undefined || (value !== '' && (automatic || !valid(value)))) invalid()
  const focus = focusAt(model, change)
  const found = locate(context)?.get(change.bar)
  if (!found) throw new EngineError('unsupported_edit', 'Edit this rehearsal mark in score.ly.')
  const { at, end, info, gap = ' ' } = found
  if (!automatic && !value) {
    if (at === end) invalid('This measure has no rehearsal mark.')
    const span = removal(source, found)
    return { source: source.slice(0, span.start) + source.slice(span.end), focus }
  }
  if (info.value === value && !!info.automatic === automatic) return { source, focus }
  const text = automatic ? '\\mark' + gap + '\\default' : '\\sectionLabel' + gap + JSON.stringify(value)
  return { source: source.slice(0, at) + text + (at === end ? ' ' : '') + source.slice(end), focus }
}

module.exports = { rehearsalMap, editRehearsal }
