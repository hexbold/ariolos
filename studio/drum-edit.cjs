'use strict'

const { EngineError } = require('./engine-process.cjs')
const { drumKit } = require('./renderer/drum-kit.js')
const { readHead } = require('./chord-heads.cjs')
const { ornamentAt } = require('./ornament-notes.cjs')
const { editRestInput, freeRest } = require('./rest-input.cjs')
const { articulations, toggleArticulations } = require('./expressions.cjs')
const rhythm = require('./rhythm.cjs')

// Each canonical name has a different MIDI number. Keep the actual token
// in the file, including the distinction between half-open and open hi-hat.
const kit = new Set(drumKit.map(d => d.value))
const names = new Map()
for (const [value, aliases] of Object.entries({
  bda: 'acousticbassdrum', bd: 'bassdrum', ss: 'sidestick', sn: 'snare sna acousticsnare',
  hc: 'handclap', sne: 'electricsnare', tomfl: 'lowfloortom', hh: 'hihat hhc closedhihat',
  tomfh: 'highfloortom', hhp: 'pedalhihat hhs splashhihat', toml: 'lowtom',
  hho: 'openhihat hhho halfopenhihat', tomml: 'lowmidtom', tommh: 'himidtom',
  cymc: 'cymca crashcymbal crashcymbala', tomh: 'hightom', cymr: 'cymra ridecymbal ridecymbala',
  cymch: 'chinesecymbal', rb: 'ridebell', tamb: 'tambourine', cyms: 'splashcymbal', cb: 'cowbell',
  cymcb: 'crashcymbalb', vibs: 'vibraslap', cymrb: 'ridecymbalb', boh: 'hibongo', bol: 'lobongo',
  cghm: 'mutehiconga', cgho: 'openhiconga', cgl: 'loconga', timh: 'hitimbale', timl: 'lotimbale',
  agh: 'hiagogo', agl: 'loagogo', cab: 'cabasa', mar: 'maracas', whs: 'shortwhistle', whl: 'longwhistle',
  guis: 'shortguiro', guil: 'longguiro gui guiro', cl: 'claves', wbh: 'hiwoodblock', wbl: 'lowoodblock',
  cuim: 'mutecuica', cuio: 'opencuica', trim: 'mutetriangle', trio: 'opentriangle tri triangle',
})) for (const token of aliases.split(' ')) names.set(token, value)
const implicit = new Set(['hho', 'cghm', 'cgho', 'cuim', 'cuio', 'trim', 'hhs', 'splashhihat'])

function invalid(message = 'Choose a drum instrument.') { throw new EngineError('invalid_edit', message) }
function unsupported(message = 'Edit this drum passage in score.ly.') { throw new EngineError('unsupported_edit', message) }
function protectedMark() { unsupported('Remove the tie or marking first.') }
function occupied() { unsupported('Choose an unmarked rest or an equal-length single hit.') }

function spaces(source, at) {
  while (source[at] === ' ' || source[at] === '\t') at++
  return at
}

function readEvent({ source, locations, dynamics }, pointer, row, id) {
  const { item, tuplet, trailingCommand, graceGroup } = row
  const location = locations.get(pointer)
  const written = rhythm.writtenDuration(item)
  if (!location || !written || item.position || item.alternating || item.type === 'skip') return
  const chord = item.type === 'chord', fullRest = item.type === 'mrest'
  const heads = chord ? item.notes : item.type === 'note' ? [item] : []
  let start = location.at, at = start
  if (chord) {
    while (start && /[ \t]/.test(source[start - 1])) start--
    if (source[--start] !== '<') return
  }
  const tokens = [], drums = []
  for (const [head, note] of heads.entries()) {
    const raw = note.drum
    const name = names.get(raw) ?? raw
    if (!kit.has(name) || !source.startsWith(raw, at) ||
        (chord && locations.get(pointer + '/notes/' + head)?.at !== at)) return
    const token = chord ? readHead(source, at, raw, note) : { at, text: raw }
    if (!token) return
    tokens.push({ ...token, raw })
    drums.push(name)
    at += token.text.length
    if (chord) at = spaces(source, at)
  }
  if (chord && (!tokens.length || source[at++] !== '>')) return
  if (!tokens.length && source[at++] !== (fullRest ? 'R' : 'r')) return
  const durationAt = spaces(source, at)
  let { duration } = written
  if (duration.endsWith('/1') && !source.startsWith(duration, durationAt)) duration = duration.slice(0, -2)
  if (!source.startsWith(duration, durationAt)) return
  const ornament = ornamentAt({ source, at: durationAt + duration.length, item })
  if (!ornament) return
  const { tremolo, end } = ornament
  const post = item.post || []
  // Open/muted symbols occupy real /mN slots, but have no independent
  // parser token. Never expose them as removable source articulations.
  const slots = tremolo ? [null] : []
  for (const [h, t] of tokens.entries()) if (implicit.has(drums[h]) || implicit.has(t.raw)) slots.push(null)
  for (const t of tokens) if (t.fingering) slots.push(null)
  slots.push(...post.filter(m => !['tie', 'beam'].includes(m.kind) && m.name !== 'noBeam'))
  if (['breathe', 'caesura'].includes(trailingCommand)) slots.push(null)
  const postMarks = slots.map(m => {
    if (m?.kind === 'articulation' && articulations.has(m.name)) return { kind: m.kind, value: articulations.get(m.name) }
    if (m?.kind === 'dynamic' && (!dynamics || dynamics.has(m.value))) return { kind: m.kind, value: m.value }
    return null
  })
  const data = {
    ...id, pitches: [], drums, chord, fullRest, tremolo, ...written, duration,
    line: location.line, col: location.col, clef: 'percussion', key: null, fingering: '',
    ...(tuplet && { tuplet }), tied: post.some(m => m.kind === 'tie'),
    beam: post.find(m => m.kind === 'beam')?.value || (post.some(m => m.name === 'noBeam') ? 'off' : ''),
    headMarks: tokens.map(t => ({ tied: !!t.tied, fingering: t.fingering || '', suffix: '' })),
    postMarks, markDirections: slots.map(m => m?.dir || 'auto'),
    dynamic: postMarks.find(m => m?.kind === 'dynamic')?.value || '',
    articulation: postMarks.find(m => m?.kind === 'articulation')?.value || '',
  }
  return { data, item, start, tokens, headEnd: at, durationAt, end, post, slots, trailingCommand, graceGroup }
}

function drumEvents(context) {
  const { source, measure, stream, bar } = context
  const part = measure.bars[stream]
  if (part?.mode !== 'drum') return []
  const rows = rhythm.flatten(part.items)
  if (!rows) return []
  const events = [], timing = []
  let graces = 0
  for (const row of rows) {
    const { item, tuplet } = row
    if (item.type === 'grace') graces += item.items.length
    if (!rhythm.timed.has(item.type)) continue
    const id = { stream, bar: measure.label, index: events.length }
    if (graces) id.engravingIndex = id.index + graces
    const pointer = '/measures/' + bar + '/bars/' + stream + row.path
    const event = readEvent(context, pointer, row, id)
    events.push(event)
    const written = !event && rhythm.writtenDuration(item)
    timing.push(event || (written && { data: { ...written, tuplet } }))
  }
  rhythm.setTimes(timing)
  for (const [i, event] of events.entries()) {
    if (!event) continue
    const next = events[i + 1]
    if (!next && i + 1 < events.length) event.data.gapAfter = true
    if (Number.isFinite(event.onset)) event.data.onset = event.onset
    if (Number.isSafeInteger(event.onset) && freeRest(source, event)) {
      event.data.freeRest = true
      // Drum step entry stays in this measure.
      if (!next || !/^[ \t]*$/.test(source.slice(event.end, next.start))) event.data.restBarrierAfter = true
    }
  }
  return events
}

// A tie can start in a previous bar or on just one head in a chord. Never
// change the instrument, rhythm or number of heads on one end in isolation.
function checkTies({ model, i, focus }, event) {
  if (event.data.tied || event.tokens.some(t => t.tied)) protectedMark()
  if (!event.tokens.length || (!i && !focus.index)) return
  const bar = model.measures[focus.index ? i : i - 1].bars[focus.stream]
  const rows = rhythm.flatten(bar?.items)?.filter(r => rhythm.timed.has(r.item.type))
  const previous = rows?.at(focus.index - 1)?.item
  if (!previous) unsupported()
  const tied = note => note.post?.some(m => m.kind === 'tie')
  if (tied(previous) || previous.notes?.some(tied)) protectedMark()
}

function unique(drums) {
  if (!Array.isArray(drums) || drums.length > kit.size) invalid()
  for (const name of drums) if (!kit.has(name)) invalid()
  if (new Set(drums).size !== drums.length) invalid('This instrument is already in the chord.')
}

function unmarked(event) {
  if (event.post.length || event.trailingCommand || event.graceGroup || event.data.tremolo ||
      event.tokens.some(t => t.finger || t.tie)) protectedMark()
}

// Do not insert rests inside a manual beam, even between two heads that
// carry neither the opening nor the closing bracket themselves.
function checkBeam(events, event) {
  let open = false
  for (const e of events) {
    if (e === event) break
    if (e?.data.beam === '[') open = true
    if (e?.data.beam === ']') open = false
  }
  if (open || event.data.beam) protectedMark()
}

function changeHit({ source, focus }, event, text, head) {
  // A chord bracket can be the only separator after a compact command.
  if (/^[A-Za-z]/.test(text) && /[A-Za-z]/.test(source[event.start - 1] || '')) text = ' ' + text
  return { source: source.slice(0, event.start) + text + source.slice(event.headEnd), focus: { ...focus, head } }
}

function editHeads(ctx, event, events, operation, value) {
  const { source, focus } = ctx
  const { head } = focus
  const { tokens, data } = event
  const token = tokens[head]
  if (!token) invalid('Select a drum hit.')
  if (operation === 'replace' && data.drums[head] === value) return { source, focus }
  checkTies(ctx, event)
  if (operation === 'replace') {
    unique(data.drums.with(head, value))
    return { source: source.slice(0, token.at) + value + source.slice(token.at + token.raw.length), focus }
  }
  if (operation === 'add') {
    unique([...data.drums, value])
    if (!data.chord) return changeHit(ctx, event, '<' + token.text + ' ' + value + '>', 1)
    const last = tokens.at(-1), at = last.at + last.text.length
    return { source: source.slice(0, at) + ' ' + value + source.slice(at), focus: { ...focus, head: tokens.length } }
  }
  if (operation === 'rest' || tokens.length === 1) {
    unmarked(event)
    checkBeam(events, event)
    const full = events.length === 1 && !data.tuplet && focus.bar !== '0'
    return changeHit(ctx, event, full ? 'R' : 'r', 0)
  }
  if (token.finger) protectedMark()
  if (tokens.length === 2) {
    const keep = tokens[1 - head]
    return changeHit(ctx, event, keep.finger ? '<' + keep.text + '>' : keep.text, 0)
  }
  const start = head ? tokens[head - 1].at + tokens[head - 1].text.length : token.at
  const end = head ? token.at + token.text.length : tokens[1].at
  const space = /[a-z]/.test(source[start - 1] || '') && /[a-z]/.test(source[end] || '') ? ' ' : ''
  return { source: source.slice(0, start) + space + source.slice(end),
    focus: { ...focus, head: Math.min(head, tokens.length - 2) } }
}

function enter(ctx, event, events) {
  const { source, change, focus, marks } = ctx
  const { operation, duration, offset, drums } = change
  const { data } = event
  const input = operation === 'input'
  rhythm.ticks(duration)
  if (input) unique(drums)
  const music = input && (drums.length === 0 ? 'r' : drums.length === 1 ? drums[0] : '<' + drums.join(' ') + '>')
  if (offset !== undefined) {
    checkBeam(events, event)
    // editRestInput only writes the token already validated against the kit.
    return editRestInput({ source, event, events, change: { action: 'input', pitch: music, duration, offset },
      focus, checkPitch: () => music })
  }
  if (input && data.drums.length) {
    if (duration !== data.duration) occupied()
    if (drums.length === 1 && data.drums.length === 1) return editHeads(ctx, event, events, 'replace', drums[0])
    if (drums.length === data.drums.length && drums.every(d => data.drums.includes(d))) return { source, focus }
    occupied()
  }
  if (!input && duration === data.duration) return { source, focus }
  if (!data.drums.length && !data.freeRest && !(data.tuplet && !event.post.length && !event.trailingCommand)) occupied()
  checkTies(ctx, event)
  if (duration !== data.duration) checkBeam(events, event)
  // The native player counts flags towards a one-note roll. Crossing
  // from sn4:32 to sn8:32 would halve its attack rate at the same tempo.
  const base = parseInt(duration, 10)
  if (data.tremolo && base !== event.item.dur.base && Math.max(base, event.item.dur.base) > 4) protectedMark()
  const head = input ? music : data.fullRest ? 'r' : source.slice(event.start, event.headEnd)
  const { markings, tail } = rhythm.fit(source, event, events, duration, marks(source, event).end)
  const text = head + source.slice(event.headEnd, event.durationAt) + duration + markings
  // Consuming a rest may join an instruction and the next attack: \p r4hh4.
  const gap = /[a-zA-Z]$/.test(text) && /^[a-zA-Z]/.test(tail) ? ' ' : ''
  return { source: source.slice(0, event.start) + text + gap + tail, focus }
}

function editDrum(ctx) {
  const { source, model, i, change, focus, changeMark } = ctx
  const { action, operation, value, offset } = change
  const events = drumEvents({ ...ctx, measure: model.measures[i], stream: focus.stream, bar: i })
  const event = events[focus.index]
  if (!event) unsupported()
  if (!Number.isSafeInteger(focus.head) || focus.head < 0 || focus.head >= Math.max(1, event.tokens.length))
    invalid('Unknown note in this chord.')
  if (change.direction !== undefined || change.swap !== undefined || (action === 'drum' && change.to !== undefined))
    invalid('Choose a single existing marking.')
  if (action === 'articulation' || action === 'dynamic') {
    if (!event.tokens.length) invalid('Select a drum hit.')
    if (change.to !== undefined) return ctx.moveMark(source, model, ctx.locations, event, change)
    return { source: changeMark(source, event, change), focus }
  }
  if (action !== 'drum' || change.markIndex !== undefined || (offset !== undefined && operation !== 'input')) invalid()
  if (operation === 'toggleArticulation') {
    if (!event.tokens.length) invalid('Select a drum hit.')
    const [{ start, end, text }] = toggleArticulations({
      source, selected: [event], value, marks: ctx.marks, separateCommand: ctx.separateCommand,
    })
    return { source: source.slice(0, start) + text + source.slice(end), focus }
  }
  if (operation === 'duration' || operation === 'input') return enter(ctx, event, events)
  if (!['replace', 'add', 'delete', 'rest'].includes(operation)) invalid()
  return editHeads(ctx, event, events, operation, value)
}

module.exports = { drumEvents, editDrum }
