'use strict'

// Performed time in the bar stays separate from written time inside a tuplet.
// The caller validates and engraves each candidate before writing.
const { EngineError } = require('./engine-process.cjs')
const invalid = message => { throw new EngineError('invalid_edit', message) }
const unsupported = message => { throw new EngineError('unsupported_edit', message) }
const timed = new Set(['note', 'chord', 'rest', 'mrest', 'skip'])
const simple = new Set([...timed, 'clef', 'ottava', 'command'])
const durations = ['1', '2', '4', '8', '16', '32', '64', '128']

// 512 units per whole note keep all supported values exact, including a
// double-dotted 128th. A remainder below a 128th cannot always be expressed.
function ticks(duration) {
  const match = typeof duration === 'string' && /^(1|2|4|8|16|32|64|128)(\.{0,2})$/.exec(duration)
  if (!match) invalid('Choose a note value from a whole note to a 128th, with up to two dots.')
  return [512, 768, 896][match[2].length] / Number(match[1])
}

const written = new Map(durations.flatMap(base => ['', '.', '..'].map(dots => [ticks(base + dots), base + dots])))

// The literal duration locates the next token in the file. A scaled rest
// or one half of an alternating tremolo occupies a different number of ticks.
function writtenDuration(item) {
  const { base, dots = 0, scale } = item.dur || {}
  if (!Number.isInteger(dots) || dots < 0 || dots > 2) return
  const ordinary = durations.includes(String(base))
  if (item.alternating) return { duration: item.alternating.value, durationTicks: ticks(item.alternating.duration) }
  if (ordinary && !scale) return { duration: base + '.'.repeat(dots) }
  if (item.type !== 'mrest' || (!ordinary && !['breve', 'longa'].includes(base))) return
  const [num, den] = scale || [1, 1]
  if (![num, den].every(n => Number.isSafeInteger(n) && n > 0)) return
  const whole = ordinary ? 1 / base : base === 'breve' ? 2 : 4
  const durationTicks = 512 * whole * (2 - 2 ** -dots) * num / den
  if (!Number.isSafeInteger(durationTicks) || durationTicks < 4 || durationTicks > 256 * 512 || durationTicks % 4) return
  const duration = (ordinary ? base : '\\' + base) + '.'.repeat(dots) + (scale ? '*' + num + '/' + den : '')
  return { duration, durationTicks }
}

const eventTicks = data => data.durationTicks ?? ticks(data.duration)

// A greedy split can leave one or two ticks, even when an exact spelling
// exists. Minimize the number of fragments, then dots. Among equal spellings
// prefer the value aligned to its own beat at the current position.
function speller(length, reject) {
  const values = durations.flatMap(base => ['', '.', '..'].map(dots => ({
    text: base + dots, duration: ticks(base + dots), unit: ticks(base), cost: 2 * length + 1 + dots.length,
  }))).sort((a, b) => b.duration - a.duration)
  const best = [0]
  return (amount, offset) => {
    for (let n = best.length; n <= amount; n++) {
      let cost = Infinity
      for (const v of values) if (v.duration <= n) cost = Math.min(cost, v.cost + best[n - v.duration])
      best.push(cost)
    }
    if (!Number.isFinite(best[amount])) reject()
    const parts = []
    while (amount > 0) {
      let next
      for (const v of values) {
        if (v.duration > amount || v.cost + best[amount - v.duration] !== best[amount]) continue
        next ??= v
        if (offset % v.unit === 0) { next = v; break }
      }
      parts.push(next.text)
      amount -= next.duration
      offset += next.duration
    }
    return parts
  }
}

function padding(start, length) {
  const rests = []
  while (length > 0) {
    const value = durations.find(d => ticks(d) <= length && start % ticks(d) === 0)
    if (!value) unsupported('The remaining time cannot be filled with ordinary rests.')
    rests.push('r' + value)
    length -= ticks(value)
    start += ticks(value)
  }
  return rests.length ? ' ' + rests.join(' ') : ''
}

// A two-note tremolo occupies two engraving positions, regardless of its
// attack count. The parser locates each child, but not the repeat command.
// Keep a logical half-duration for the timeline and for restoring the pair.
function alternatingPair(parent, start) {
  const { count, music } = parent
  const pair = music?.items
  if (parent.kind !== 'tremolo' || music?.type !== 'seq' || pair?.length !== 2 ||
      !Number.isSafeInteger(count) || count < 1) return
  const base = pair[0].dur?.base
  if (![8, 16, 32, 64, 128].includes(base) || !pair.every(item =>
    ['note', 'chord'].includes(item.type) && item.dur?.base === base &&
    !item.dur.dots && !item.dur.scale && item.tremolo === undefined)) return
  const value = String(base)
  const duration = written.get(ticks(value) * count)
  if (!duration) return
  return pair.map((item, index) => ({ ...item, alternating: { start, index, count, value, duration } }))
}

function graceBefore(group, principal) {
  return group.type === 'grace' && ['note', 'chord'].includes(principal?.type) &&
    group.items?.length && group.items.every(note => note.type === 'note' && !note.post?.length)
}

// Keep the native path for every item. The optional reading mode allows
// grace groups inside tuplets without exposing them to rhythm rewrites.
function flatten(items, { tupletGraces = false } = {}) {
  if (!Array.isArray(items)) return
  const flat = []
  let number = 0
  for (const [i, parent] of items.entries()) {
    // A grace group consumes engraving anchors but no written beats.
    // Keep the group alongside its principal note, outside the timed list.
    if (parent.type === 'grace') {
      if (!graceBefore(parent, items[i + 1])) return
      flat.push({ item: parent, path: '/items/' + i })
      continue
    }
    if (parent.type === 'repeat') {
      const pair = alternatingPair(parent, number)
      if (!pair) return
      for (const [j, item] of pair.entries()) {
        const next = j === 1 && items[i + 1]
        flat.push({ item, path: '/items/' + i + '/music/items/' + j, alternating: item.alternating,
          trailingCommand: next?.type === 'command' ? next.name : undefined })
      }
      number += 2
      continue
    }
    const grouped = parent.type === 'tuplet'
    const children = grouped ? parent.items : [parent]
    if (!children?.every((child, j) => simple.has(child.type) ||
        (grouped && tupletGraces === true && graceBefore(child, children[j + 1])))) return
    const start = number
    const count = grouped && children.filter(child => timed.has(child.type)).length
    if (grouped && (!count || !parent.ratio?.every(n => Number.isSafeInteger(n) && n > 0))) return
    for (const [j, item] of children.entries()) {
      const path = '/items/' + i + (grouped ? '/items/' + j : '')
      if (item.type === 'grace') {
        flat.push({ item, path })
        continue
      }
      const tuplet = grouped && { actual: parent.ratio[0], normal: parent.ratio[1], start, count, index: number - start }
      const next = grouped ? (children[j + 1] ?? items[i + 1]) : items[i + 1]
      const previous = flat.at(-1)
      const graceGroup = previous?.item.type === 'grace' ? { ...previous.item, path: previous.path } : undefined
      flat.push({ item, path, tuplet, graceGroup, trailingCommand: next?.type === 'command' ? next.name : undefined })
      if (timed.has(item.type)) number++
    }
  }
  return flat
}

function setTimes(events) {
  let beat = 0, local = 0
  for (const event of events) {
    if (!event) { beat = local = NaN; continue }
    const group = event.data.tuplet
    if (!group || !group.index) local = 0
    // Scale cumulative written durations once per boundary. Never add a
    // rounded third repeatedly to compute the start of the following beat.
    const position = () => beat + (group ? local * group.normal / group.actual : local)
    event.onset = position()
    event.writtenOnset = group ? local : beat
    local += eventTicks(event.data)
    event.finish = position()
    if (!group || group.index === group.count - 1) beat = Number.isSafeInteger(event.finish) ? event.finish : NaN
  }
}

// The parser emits breath marks as separate commands. Treat them as part
// of the preceding position during a copy or a change of written duration.
function withBreath(source, event, last) {
  if (event.trailingCommand) {
    const at = last + /^[ \t]*/.exec(source.slice(last))[0].length
    const token = '\\' + event.trailingCommand
    if (!['breathe', 'caesura'].includes(event.trailingCommand) || !source.startsWith(token, at))
      unsupported('Edit the following command in score.ly.')
    last = at + token.length
  }
  return last
}

function fit(source, event, events, duration, markedEnd) {
  const { writtenOnset, data } = event
  if (data.alternating) unsupported('Remove the alternating tremolo first.')
  if (!Number.isSafeInteger(writtenOnset)) unsupported('Cannot determine the beat of this note.')
  const length = ticks(duration)
  const start = writtenOnset + length
  let available = eventTicks(data), last = withBreath(source, event, markedEnd)
  if (data.tremolo && Number(data.tremolo) <= parseInt(duration, 10))
    unsupported('Choose a shorter tremolo subdivision.')
  const markings = source.slice(event.durationAt + data.duration.length, last)
  for (let i = data.index + 1; available < length; i++) {
    const next = events[i]
    if (next?.item?.type !== 'rest' || next.post.length || next.trailingCommand ||
        next.data.tuplet?.start !== data.tuplet?.start || !/^[ \t]*$/.test(source.slice(last, next.start)))
      unsupported('A longer value needs unmarked rests immediately after this note in the same bar.')
    available += ticks(next.data.duration)
    last = next.end
  }
  return { markings, tail: padding(start, available - length) + source.slice(last) }
}

function makeTuplet(source, event, events, change, focus, marks) {
  if (event.data.alternating) unsupported('Remove the alternating tremolo first.')
  if (event.data.tuplet) unsupported('Nested tuplets require the source editor.')
  if (event.trailingCommand || event.data.tied || event.tokens.some(t => t.tied))
    unsupported('Remove the outgoing tie or command before creating a tuplet.')
  const { actual = 3, normal = 2, duration = event.data.duration } = change
  if (!Number.isSafeInteger(actual) || actual < 2 || actual > 128 ||
      !Number.isSafeInteger(normal) || normal < 1 || normal === actual)
    invalid('Choose a valid tuplet ratio.')
  const unit = written.get(ticks(duration) / normal)
  if (!unit) unsupported('Choose a longer or compatible note value for this tuplet.')
  if (event.data.tremolo && Number(event.data.tremolo) <= parseInt(unit, 10))
    unsupported('Choose a shorter tremolo subdivision.')
  const { markings, tail } = fit(source, event, events, duration, marks(source, event).end)
  const head = event.tokens.length ? source.slice(event.start, event.durationAt) : 'r'
  const music = head + unit + markings + (' r' + unit).repeat(actual - 1)
  const group = '\\tuplet ' + actual + '/' + normal + ' { ' + music + ' }'
  return { source: source.slice(0, event.start) + group + tail, focus }
}

// The parser supplies child offsets, not brace offsets. Match the precise
// wrapper adjoining those children. Never consume a command or annotation.
function bounds(source, members, marks) {
  const first = members[0]
  const { actual, normal, count, index } = first.data.tuplet
  if (index !== 0 || count !== members.length || members.some(e => !e)) unsupported('Select the entire tuplet.')
  const start = source.lastIndexOf('\\tuplet', first.start)
  const prefix = /^\\tuplet[ \t]+(\d+)\/(\d+)[ \t]*\{[ \t]*$/.exec(source.slice(start, first.start))
  if (start < 0 || !prefix || +prefix[1] !== actual || +prefix[2] !== normal)
    unsupported('Edit this tuplet in score.ly.')
  let at = first.start
  for (const e of members) {
    if (!/^[ \t]*$/.test(source.slice(at, e.start))) unsupported('Edit this tuplet in score.ly.')
    at = marks(source, e).end
  }
  while (source[at] === ' ' || source[at] === '\t') at++
  if (source[at] !== '}') unsupported('Edit this tuplet in score.ly.')
  return { start, end: at + 1 }
}

function dissolveTuplet(source, event, events, focus, marks) {
  const group = event.data.tuplet
  if (!group) invalid('Select a note or rest inside a tuplet.')
  const members = events.slice(group.start, group.start + group.count)
  const first = members[0]
  if (!first || members.slice(1).some(e => e?.item?.type !== 'rest' || e.post.length))
    unsupported('Only unmarked rests may follow the first note in a tuplet you dissolve.')
  const { start, end } = bounds(source, members, marks)
  const length = members.reduce((sum, e) => sum + ticks(e.data.duration), 0) * group.normal / group.actual
  const duration = written.get(length)
  if (!duration) unsupported('This tuplet does not fit a single note value.')
  const wholeRest = !first.tokens.length && group.count === events.length && !first.post.length && focus.bar !== '0'
  const head = wholeRest ? 'R' : source.slice(first.start, first.durationAt)
  const music = head + duration + source.slice(first.durationAt + first.data.duration.length, marks(source, first).end)
  return { source: source.slice(0, start) + music + source.slice(end), focus: { ...focus, index: group.start, head: 0 } }
}

function copyMusic(source, group, marks) {
  const text = []
  for (let i = 0; i < group.length;) {
    const event = group[i]
    if (event.data.alternating) unsupported('Remove the alternating tremolo first.')
    const tuplet = event.data.tuplet
    if (tuplet) {
      const { start, end } = bounds(source, group.slice(i, i + tuplet.count), marks)
      text.push(source.slice(start, withBreath(source, group[i + tuplet.count - 1], end)))
      i += tuplet.count
    } else {
      text.push(source.slice(event.grace?.start ?? event.start, withBreath(source, event, marks(source, event).end)))
      i++
    }
  }
  return text.join(' ')
}

module.exports = { speller, durations, ticks, writtenDuration, eventTicks, padding, timed, flatten, setTimes, fit, makeTuplet, dissolveTuplet, copyMusic, bounds, withBreath }
