'use strict'

const { EngineError } = require('./engine-process.cjs')
const { playback } = require('./engine.cjs')
const { parseMidi } = require('./renderer/player-midi.js')
const { linearAssemblies, focusAt } = require('./assembly.cjs')
const { meterRows, meterLength } = require('./meter-change.cjs')
const { definitions } = require('./rebar-score.cjs')
const { restFor } = require('./append-bar.cjs')
const { voicesInBar } = require('./voices.cjs')
const { bounds, withBreath, speller, flatten, timed, writtenDuration, setTimes } = require('./rhythm.cjs')

function invalid(message) { throw new EngineError('invalid_edit', message) }
function unsupported(message = 'Edit these bar boundaries in score.ly.') {
  throw new EngineError('unsupported_edit', message)
}

// Strict notation has no invisible measureLength override. Keep the written
// beat unit when possible and change it only to express the exact duration.
const beat = info => 512 / Number(info.meter.split('/')[1])
const signature = info => (info.groups ? info.groups.join(',') + ' ' : '') + info.meter
function meter(length, unit, groups) {
  if (!Number.isSafeInteger(length) || length < 4 || length % 4) unsupported()
  while (length % unit) unit /= 2
  while (length / unit > 256) unit *= 2
  if (unit > 512 || length % unit) unsupported()
  const result = { meter: length / unit + '/' + 512 / unit }
  if (groups?.length > 1) {
    if (groups.some(group => group % unit)) unsupported()
    result.groups = groups.map(group => group / unit)
  }
  return result
}

function signatures(before, cut) {
  const unit = before.reduce((n, info) => Math.min(n, beat(info)), 512)
  const length = before.reduce((n, info) => n + meterLength(info.meter), 0)
  const groups = before.some(info => info.groups) ? before.flatMap(info =>
    info.groups?.map(n => n * beat(info)) || [meterLength(info.meter)]) : []
  if (!cut) return [meter(length, unit, groups)]
  const left = [], right = []
  let at = 0
  for (const group of groups) {
    const first = Math.max(0, Math.min(group, cut - at))
    if (first) left.push(first)
    if (first < group) right.push(group - first)
    at += group
  }
  return [meter(cut, unit, left), meter(length - cut, unit, right)]
}

// A spacer has no selectable head, but still consumes a parser index and
// must remain silent and invisible in both halves of a secondary voice.
function spacers(source, voice, stream, i, events) {
  const leaves = flatten(voice.measure.bars[stream].items)?.filter(row => timed.has(row.item.type))
  if (leaves?.length !== events.length) unsupported()
  for (const [j, event] of events.entries()) {
    if (event) continue
    const { item, path, tuplet, trailingCommand } = leaves[j]
    const start = voice.locations.get('/measures/' + i + '/bars/' + stream + path)?.at
    const written = writtenDuration(item)
    if (item.type !== 'skip' || !written || item.post?.length || trailingCommand ||
        !Number.isSafeInteger(start) || !source.startsWith('s' + written.duration, start)) unsupported()
    events[j] = { start, durationAt: start + 1, end: start + 1 + written.duration.length,
      item, post: [], tokens: [], data: { ...written, index: j, tuplet, pitches: [] } }
  }
  setTimes(events)
}

// Read whole parser groups, tuplet braces and graces included. Nothing in an
// unrecognised gap may vanish when joined bars lose their wrappers.
function readBar({ source, model, locations, rows, defs, eventsInBar, marks }, staff, i) {
  const stream = model.streams[staff], measure = model.measures[i], content = measure.bars[stream]
  if (content.comments?.some(s => s.trimStart().startsWith('@')) || content.trailing_comment?.trimStart().startsWith('@'))
    unsupported()
  const drum = content.mode === 'drum'
  if (drum && !content.items.every(item => ['rest', 'mrest', 'skip'].includes(item.type))) unsupported()
  const single = drum ? { ...measure, bars: { [stream]: { items: content.items } } } : measure
  const voices = voicesInBar(model, locations, i, stream) || [{ measure: single, locations, offset: 0 }]
  const def = defs[i][staff]
  let cursor = def.start + def.name.length
  const parts = voices.map((voice, v) => {
    const events = eventsInBar(source, voice.locations, voice.measure, stream, i, {})
    if (!events.every(Boolean)) spacers(source, voice, stream, i, events)
    if (!events.length || events.at(-1).finish !== meterLength(rows[i].info.meter)) unsupported()
    const full = events.some(e => e.data.fullRest)
    if (full && (events.length !== 1 || !events[0].data.freeRest)) unsupported()
    const units = []
    for (let j = 0; j < events.length;) {
      const event = events[j], group = event.data.tuplet
      const token = group ? bounds(source, events.slice(j, j + group.count), marks)
        : { start: event.grace?.start ?? event.start, end: marks(source, event).end }
      j += group?.count || 1
      const last = events[j - 1]
      const end = withBreath(source, last, token.end)
      const gap = source.slice(cursor, token.start)
      if (token.start < cursor || end > def.end) unsupported()
      if (units.length) {
        if (gap.trim()) unsupported()
      } else if (v) {
        if (!/^\s*\}\s*\\\\\s*\{\s*$/.test(gap)) unsupported()
      } else {
        const head = /^\s*=\s*(\\drummode\s*)?\{\s*(<<\s*\{\s*)?$/.exec(gap)
        if (!head || !!head[1] !== drum || !!head[2] !== (voices.length > 1)) unsupported()
      }
      units.push({ start: token.start, end, event, finish: last.finish })
      cursor = end
    }
    return { start: units[0].start, end: cursor, units, events, full, offset: voice.offset }
  })
  const tail = voices.length > 1 ? /^\s*\}\s*>>\s*\}$/ : /^\s*\}$/
  if (!tail.test(source.slice(cursor, def.end))) unsupported()
  return { parts, drum }
}

// Only an event that actually straddles the cut needs to be rewritten.
// Keep accidentals and fingering on its first attack, and any outgoing
// whole tie on its last fragment. Never turn a partial tie into a full one.
function fragments({ source, marks, spell, cut }, { event, end }) {
  const { data, post, onset, finish } = event
  if (data.tuplet || data.tremolo || event.trailingCommand || event.tokens.some(token => token.tied) ||
      (!event.tokens.length && post.length)) unsupported()
  const tie = data.tied && post.at(-1)
  for (const mark of post) {
    if (mark === tie && mark.kind === 'tie') continue
    if (['dynamic', 'fingering', 'text', 'hairpin', 'slur', 'phrasing_slur'].includes(mark.kind)) continue
    if (mark.kind === 'articulation' && ['accent', 'tenuto', 'upbow', 'downbow'].includes(mark.name)) continue
    unsupported()
  }
  const at = tie ? marks(source, event, tie).start : end
  const head = source.slice(event.start, event.durationAt), signs = source.slice(event.end, at)
  const plain = data.chord ? '<' + data.pitches.join(' ') + '>' : data.pitches[0] || head
  const a = spell(cut - onset, onset), b = spell(finish - cut, 0)
  const words = a.concat(b).map((value, j) => {
    const tail = j === a.length + b.length - 1 ? source.slice(at, end) : event.tokens.length ? '~' : ''
    return (j ? plain : head) + value + (j ? '' : signs) + tail
  })
  return { left: words.slice(0, a.length).join(' '), right: words.slice(a.length).join(' '),
    count: b.length, ties: event.tokens.length ? words.length - 1 : 0 }
}

function splitVoice(context, { start, end, units, events, full }) {
  const { source, cut, after } = context
  if (full) return { left: restFor(after[0].meter), right: restFor(after[1].meter), count: 1, ties: 0 }
  const unit = units.find(u => u.finish > cut)
  if (!unit) unsupported()
  const { event } = unit
  let beam = false
  for (const e of events) {
    if (e.onset >= cut) break
    if (e.data.beam === '[') beam = true
    if (e.data.beam === ']') beam = false
  }
  if (beam) unsupported()
  const left = source.slice(start, unit.start)
  const count = events.length - event.data.index
  if (event.onset === cut)
    return { left: left.trimEnd(), right: source.slice(unit.start, end), count, ties: 0 }
  const parts = fragments(context, unit)
  return { left: left + source.slice(unit.start, event.start) + parts.left,
    right: parts.right + source.slice(unit.end, end), count: count - 1 + parts.count, ties: parts.ties }
}

function joinVoice({ source, after, spell }, parts) {
  if (parts.every(p => p.full)) return { left: restFor(after[0].meter), count: 1, ties: 0 }
  let count = 0, offset = 0
  const music = parts.map(part => {
    const length = part.events.at(-1).finish
    const rest = part.full && spell(length, offset)
    count += rest ? rest.length : part.events.length
    offset += length
    return rest ? rest.map(d => 'r' + d).join(' ') : source.slice(part.start, part.end)
  })
  return { left: music.join(' '), count, ties: 0 }
}

// Patch only native definition slices, assembly references and signatures.
// A label appearing in a quoted instruction or comment is never a target.
function rewriteStaff(context, staff, patches) {
  const { source, model, defs, assemblies, rows, start, stop, after } = context
  const stream = model.streams[staff], assembly = assemblies.get(stream)
  const first = rows[start], next = rows[stop], previous = rows[start - 1]?.info
  const value = signature(after[0]), current = first.signatures[staff]
  const inherit = !!previous && signature(previous) === value
  if (current) patches.push({ start: current.at, end: current.end + Number(inherit && source[current.end] === ' '),
    text: inherit ? '' : '\\time ' + value })
  else if (!inherit) patches.push({ start: first.points[staff], end: first.points[staff], text: '\\time ' + value + ' ' })
  if (next && !next.info.explicit && signature(next.info) !== signature(after.at(-1)))
    patches.push({ start: next.points[staff], end: next.points[staff], text: '\\time ' + signature(next.info) + ' ' })
  const shift = after.length - (stop - start)
  for (let i = start; i < model.measures.length; i++) {
    const { name, start: pos, end } = defs[i][staff], row = assembly[i], at = row.end
    if (!source.startsWith('\\' + name, at)) unsupported()
    if (i >= stop) {
      const text = stream + '.' + (Number(model.measures[i].label) + shift)
      patches.push({ start: pos, end: pos + name.length, text }, { start: at + 1, end: at + 1 + name.length, text })
      continue
    }
    const check = /^\s*\|/.exec(source.slice(at + 1 + name.length))
    if (!check) unsupported()
    const barEnd = at + 1 + name.length + check[0].length
    if (i === start) {
      if (after.length === 2) {
        const second = signature(after[1]), number = Number(model.measures[i].label) + 1
        const command = value === second ? '' : '\\time ' + second + ' '
        patches.push({ start: barEnd, end: barEnd, text: ' ' + command + '\\' + stream + '.' + number + ' |' })
      }
      continue
    }
    if (row.items.some(item => item.type !== 'comment' && item.type !== 'time' && item.kind !== 'time')) unsupported()
    const time = rows[i].signatures[staff]
    if (time) patches.push({ start: time.at - Number(source[time.at - 1] === ' '), end: time.end, text: '' })
    patches.push({ start: at - Number(source[at - 1] === ' '), end: barEnd, text: '' })
    const line = /^[ \t]*\r?\n/.exec(source.slice(end))
    patches.push({ start: pos, end: end + (line?.[0].length || 0), text: '' })
  }
}

// The MIDI time signatures change, so compare attacks, releases, instruments and
// dynamics at absolute times, allowing float error at the added barlines.
async function guardPlayback(source, result, signal) {
  async function audio(text) {
    try {
      const { midi, bar_map } = await playback(text, { signal })
      return parseMidi(midi, bar_map)
    } catch (error) {
      if (error.code === 'invalid_score') unsupported()
      throw error
    }
  }
  const [before, after] = await Promise.all([audio(source), audio(result)])
  const same = (a, b) => Math.abs(a - b) < 1e-8
  const keys = ['channel', 'key', 'velocity', 'program', 'bank']
  if (!same(before.duration, after.duration) || before.notes.length !== after.notes.length ||
      before.notes.some((a, i) => {
        const b = after.notes[i]
        return !same(a.time, b.time) || !same(a.end, b.end) || keys.some(k => a[k] !== b[k])
      })) unsupported('Changing the bar boundaries would alter playback.')
}

async function editDivideBar(context) {
  const { source, model, change, patchRange, signal } = context
  const focus = focusAt(model, change), split = change.action === 'splitBar'
  const start = model.measures.findIndex(m => m.label === change.bar)
  const stop = split ? start + 1 : change.endBar === undefined ? start + 2
    : model.measures.findIndex(m => m.label === change.endBar) + 1
  if (split && change.endBar !== undefined) invalid('Choose one full bar to split.')
  if (!split && (change.action !== 'joinBars' || stop < start + 2 || stop > model.measures.length))
    invalid('Choose at least two consecutive full bars.')
  const assemblies = linearAssemblies(context)
  const meters = meterRows({ ...context, assemblies })
  if (!meters || change.bar === '0') unsupported()
  const rows = [...meters.values()], before = rows.slice(start, stop).map(row => row.info)
  const defs = await definitions(context)
  const work = { ...context, assemblies, rows, defs, start, stop }
  const staff = model.streams.indexOf(change.stream), selection = readBar(work, staff, start)
  const selected = selection.parts.find(p => p.events[change.index - p.offset])
  if (!selected) unsupported()
  const cut = split && selected.events[change.index - selected.offset].onset
  if (split && cut === 0) invalid('Choose a note or rest after the start of the bar.')
  const after = signatures(before, cut)
  const spell = speller(before.reduce((n, info) => n + meterLength(info.meter), 0), unsupported)
  const plan = { ...work, after, cut, spell }
  const patches = [], lines = []
  let ties = 0
  if (split) focus.bar = String(Number(change.bar) + 1)
  for (const [s, stream] of model.streams.entries()) {
    const bars = before.map((_, n) => s === staff && !n ? selection : readBar(work, s, start + n))
    const { parts, drum } = bars[0]
    if (bars.some(bar => bar.parts.length !== parts.length || bar.drum !== drum)) unsupported()
    let offset = 0
    const right = parts.map((part, v) => {
      const output = split ? splitVoice(plan, part) : joinVoice(plan, bars.map(bar => bar.parts[v]))
      if (part === selected) focus.index = offset + (split ? 0 : change.index - part.offset)
      offset += output.count
      ties += output.ties
      patches.push({ start: part.start, end: part.end, text: output.left })
      return output.right
    })
    if (split) {
      const music = right.length === 1 ? right[0] : '<< { ' + right.join(' } \\\\ { ') + ' } >>'
      lines.push(stream + '.' + focus.bar + ' = ' + (drum ? '\\drummode ' : '') + '{ ' + music + ' }')
    }
    rewriteStaff(plan, s, patches)
  }
  if (split) {
    const end = defs[start].at(-1).end
    const newline = /^[ \t]*(?:%[^\r\n]*)?(\r?\n)/.exec(source.slice(end))
    if (!newline) unsupported()
    const at = end + newline[0].length
    patches.unshift({ start: at, end: at, text: lines.join(newline[1]) + newline[1] })
  }
  if (ties && model.tail.some(item => item.value?.type === 'lyrics')) unsupported()
  const result = patchRange(source, patches)
  await guardPlayback(source, result, signal)
  const beforeMeters = before.map(info => info.meter), afterMeters = after.map(info => info.meter)
  return { source: result, focus, summary: { start, first: change.bar, before: before.length, after: after.length,
    from: beforeMeters.join(' + '), to: afterMeters.join(' + '), beforeMeters, afterMeters, ties, staves: model.streams.length } }
}

module.exports = { editDivideBar }
