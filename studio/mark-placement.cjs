'use strict'

const { EngineError } = require('./engine-process.cjs')
const { separate } = require('./chord-heads.cjs')

function invalid(message = 'Choose a single existing marking.') {
  throw new EngineError('invalid_edit', message)
}
function unsupported(message = 'Edit these combined markings in score.ly.') {
  throw new EngineError('unsupported_edit', message)
}

// A digit inside <...> has its own parser-confirmed span. Do not replace
// the whole head: either side of the digit may also contain a partial tie.
function headSite(source, event, head) {
  const token = event.tokens[head]
  const data = event.data.headMarks[head]
  if (!event.data.chord || !token || !data || !source.startsWith(token.text, token.at) ||
      data.fingering !== token.fingering || data.tied !== token.tied) unsupported()
  const after = token.at + token.text.length
  const { start, end } = token.finger ?? { start: after, end: after }
  const text = source.slice(start, end)
  if (start < token.at || end > after || (data.fingering
    ? !/^[-^_][ \t]*[0-5]$/.test(text) || text.at(-1) !== data.fingering
    : text !== '')) unsupported()
  return { start, end, token: text, head }
}

function postSite({ source, marks }, event, mark) {
  if (!event.post.includes(mark)) invalid()
  const site = marks(source, event, mark)
  if (!site.token || source.slice(site.start, site.end) !== site.token) unsupported()
  if (mark.kind === 'fingering' && !/^[-^_][ \t]*[0-5]$/.test(site.token)) unsupported()
  return site
}

function patch({ source, separateCommand }, site, text) {
  const { start, end } = site
  // Removing the only separator between compact heads can turn <c-1f>
  // into C flat. Outside a chord the neighbouring token can be a command.
  if (site.head == null) text = separateCommand(source, start, end, text)
  else if (!text) text = separate(source, start, end, '')
  return { start, end, text }
}

function place(ctx, site) {
  const { source, change: { direction, markIndex, swap }, event, focus, patchRange } = ctx
  if (swap !== undefined || !['up', 'down', 'auto'].includes(direction))
    invalid('Choose up, down or automatic placement.')
  const old = event.data.markDirections[markIndex]
  const selected = site.head == null ? focus : { ...focus, head: site.head }
  if (old === direction) return { source, focus: selected }
  // Keep the long spelling and spacing. A neutral \staccato keeps its dash; only
  // symbols with a canonical command such as \trill can omit it.
  const body = site.token.replace(/^[-^_]/, '')
  const bare = body.startsWith('\\') && event.data.postMarks[markIndex].value.startsWith('\\')
  const sign = direction === 'up' ? '^' : direction === 'down' ? '_' : bare ? '' : '-'
  return { source: patchRange(source, [patch(ctx, site, sign + body)]), focus: selected }
}

function destination(ctx) {
  const { source, model, staffModel, locations, i, events, eventsInBar, change: { stream, to } } = ctx
  const n = model.measures.findIndex(m => m.label === to?.bar)
  if (n < 0 || to.stream !== stream || !Number.isSafeInteger(to.index) || to.index < 0)
    invalid('Move the marking to a pitched note on the same staff.')
  if (!Number.isSafeInteger(to.head) || to.head < 0) invalid('Select a chord tone.')
  // The caller has projected one voice. A missing branch or the transition
  // from a solo line to voice 1 of a parallel group breaks that voice.
  const parallel = j => staffModel.measures[j].bars[stream]?.items[0]?.type === 'sim'
  for (let j = Math.min(i, n); j <= Math.max(i, n); j++) {
    if (!model.measures[j].bars[stream]?.items.length || parallel(j) !== parallel(i))
      unsupported('Choose a target in the same voice.')
  }
  const row = n === i ? events : eventsInBar(source, locations, model.measures[n], stream, n, {})
  const event = row[to.index]
  if (!event?.tokens.length) unsupported('Move the marking to a pitched note on the same staff.')
  if (!event.tokens[to.head]) invalid('Select a chord tone.')
  if (event.data.chord) return headSite(source, event, to.head)
  // A single note stores its digit after the duration. Never guess which
  // of several independent digits should swap with the selected one.
  const digits = event.post.filter(m => m.kind === 'fingering')
  if (digits.length > 1) unsupported('The destination already has this kind of marking.')
  return digits.length ? postSite(ctx, event, digits[0]) : { start: event.end, end: event.end, token: '' }
}

function move(ctx, from) {
  const { source, change: { to, direction, action, swap }, patchRange } = ctx
  if (action !== 'fingering' || direction !== undefined || (swap !== undefined && typeof swap !== 'boolean')) invalid()
  const target = destination(ctx)
  const focus = { stream: to.stream, bar: to.bar, index: to.index, head: to.head }
  if (target.start === from.start) return { source, focus }
  if (target.token && !swap) unsupported('The destination already has this kind of marking.')
  // Direction travels with the digit. Both edits refer to the same source
  // revision, even when the target is to the left of the original digit.
  return { source: patchRange(source, [patch(ctx, from, target.token), patch(ctx, target, from.token)]), focus }
}

function editMarkPlacement(ctx) {
  const { event, change: { action, markIndex, value, to } } = ctx
  const slot = Number.isSafeInteger(markIndex) && event.data.postMarks[markIndex]
  if (!slot || slot.kind !== action || value !== undefined) invalid()
  if (action === 'dynamic') unsupported('Dynamics cannot be placed above or below the staff manually.')
  if (!['fingering', 'articulation'].includes(action)) invalid()
  const site = slot.head == null ? postSite(ctx, event, event.slots[markIndex])
    : headSite(ctx.source, event, slot.head)
  if (!site.token) invalid()
  return to === undefined ? place(ctx, site) : move(ctx, site)
}

module.exports = { editMarkPlacement }
