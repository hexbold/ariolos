'use strict'

const { EngineError } = require('./engine-process.cjs')
const { eventTicks, flatten, padding, speller, ticks, timed } = require('./rhythm.cjs')
const { freeRest } = require('./rest-input.cjs')
const { restFor } = require('./append-bar.cjs')
const { tieHeads } = require('./common-ties.cjs')

function unsupported(message) { throw new EngineError('unsupported_edit', message) }
const ambiguous = () => unsupported('Choose a whole tied note or chord without individual ties or tuplets.')
const marked = () => unsupported('This change would remove or shift a marking.')
const occupied = () => unsupported('A longer note needs unmarked rests in the same voice.')
const unspellable = () => unsupported('This duration cannot be written at that beat.')

// Plain 128ths fill any multiple of four ticks. The shortest tails in
// the other three residue classes need one or both dotted 128th values.
const dotted = ticks('128.'), doubleDotted = ticks('128..')
const shortest = [0, dotted + doubleDotted, dotted, doubleDotted]

function hasTie(item) {
  return item?.post?.some(m => m.kind === 'tie') || item?.notes?.some(hasTie) || item?.items?.some(hasTie)
}

// A spacer breaks a chain. An unreadable event carrying a tie must not
// turn a continuation into an independent attack.
function attack(rows, bar, index) {
  while (bar || index) {
    const k = index ? bar : bar - 1
    const { list, items } = rows(k)
    const j = index ? index - 1 : list.length - 1
    const previous = list[j]
    if (!previous) {
      const flat = flatten(items)
      const hidden = flat && j >= 0 ? hasTie(flat.filter(e => timed.has(e.item.type))[j]?.item) : items.some(hasTie)
      if (hidden) ambiguous()
      break
    }
    if (previous.tokens.some(t => t.tied)) ambiguous()
    if (!previous.data.tied) break
    bar = k
    index = j
  }
  return { bar, index }
}

function checkedNote(event, pitches) {
  if (!event || event.data.tuplet || event.tokens.some(t => t.tied) ||
      event.tokens.length !== pitches.size || [...tieHeads(event).values()].includes(null) ||
      event.data.pitches.some(p => !pitches.has(p)) ||
      event.post.filter(m => m.kind === 'tie').length > 1) ambiguous()
  if (event.data.tremolo || event.trailingCommand || event.data.beam ||
      event.post.some(m => m.kind === 'command')) marked()
}

function plain(event) {
  return !event.grace && !event.tokens.some(t => t.fingering || t.suffix) &&
    event.post.every(m => m.kind === 'tie' && !m.dir)
}

// Do not find a tie by searching the text: a quoted annotation may itself
// contain a tilde. Retain the original direction and position when possible.
function signs(source, event, marks, tie) {
  const end = marks(source, event).end
  const mark = event.post.find(m => m.kind === 'tie')
  if (tie !== !!mark && event.post.some(m => m.kind === 'articulation' &&
      ['staccato', 'staccatissimo', 'marcato', 'portato'].includes(m.name))) marked()
  if (mark && !tie) {
    const span = marks(source, event, mark)
    return source.slice(event.end, span.start) + source.slice(span.end, end)
  }
  return (!mark && tie ? '~' : '') + source.slice(event.end, end)
}

function silence(amount, onset, whole, spell) {
  if (!amount) return ''
  if (whole) {
    let n = amount, d = 512
    while (d > 1 && n % 2 === 0) { n /= 2; d /= 2 }
    return restFor(n + '/' + d)
  }
  if (!(onset % 4) && !(amount % 4)) return padding(onset, amount).trimStart()
  return spell(amount, onset).map(value => 'r' + value).join(' ')
}

// Works on the caller's single-voice projection. Use the voice's actual end in
// each bar (pickups, meter changes, scaled rests); never touch the assemblies.
function editTiedDuration({ source, model, staffModel = model, locations, i, events, change, focus,
  eventsInBar, marks, patchRange }) {
  const { stream, index, duration } = change
  const selected = events[index]
  if (change.action !== 'tiedDuration' || !selected?.tokens[focus.head])
    throw new EngineError('invalid_edit', 'Choose a note or chord to change its total duration.')
  const length = ticks(duration)
  const pitches = new Set(selected.data.pitches)
  const originItems = model.measures[i].bars[stream].items
  const group = staffModel.measures[i].bars[stream].items[0]
  const voice = group?.type === 'sim' ? group.items.findIndex(part => part.items === originItems) : -1
  const cache = new Map()
  function rows(k) {
    if (!cache.has(k)) {
      const measure = model.measures[k]
      if (!measure) unsupported('Add a bar to finish this note.')
      const list = k === i ? events : eventsInBar(source, locations, measure, stream, k, {})
      const original = staffModel.measures[k].bars[stream]?.items?.[0]
      const simultaneous = original?.type === 'sim'
      const items = measure.bars[stream]?.items
      // The projection also returns an empty row for an unsupported
      // simultaneous group. Guard an incoming tie in this voice only.
      if (!items || (!items.length && simultaneous && hasTie(original.items[voice]))) ambiguous()
      cache.set(k, { list, simultaneous, items })
    }
    return cache.get(k)
  }
  const start = attack(rows, i, index)
  const first = rows(start.bar).list[start.index]
  const origin = first.data
  const head = origin.pitches.indexOf(selected.data.pitches[focus.head])
  const result = { stream, bar: origin.bar, index: start.index, head }
  const continuation = origin.chord ? '<' + origin.pitches.join(' ') + '>' : origin.pitches[0]
  const spell = speller(length, unspellable)
  const patches = []
  let remaining = length, tied = true
  for (let k = start.bar; tied || remaining; k++) {
    const { list, simultaneous, items } = rows(k)
    const from = k === start.bar ? start.index : 0
    const entry = list[from]
    if (!entry || simultaneous !== rows(i).simultaneous ||
        (k !== start.bar && entry.item !== items[0])) occupied()
    const onset = entry.onset
    if (!Number.isSafeInteger(onset) || (k !== start.bar && onset)) ambiguous()
    let available = 0, end = entry.start, j = from
    const consume = (event, last) => {
      if (event.start < end || event.onset !== onset + available ||
          !/^\s*$/.test(source.slice(end, event.start))) marked()
      available += eventTicks(event.data)
      end = last
      j++
    }
    while (tied && j < list.length) {
      const event = list[j]
      checkedNote(event, pitches)
      if (event !== first && event.grace) marked()
      consume(event, marks(source, event).end)
      tied = event.data.tied
    }
    const original = available, lastNote = j
    // When the continuation is the only sounding event in a bar, restore
    // a measure rest. Do not absorb a spacer, a clef or even a marked rest.
    if (!remaining && entry.item === items[0] && list.length === items.length &&
        list.slice(j).every(e => e?.data.freeRest && freeRest(source, e))) {
      while (j < list.length) consume(list[j], list[j].end)
    }
    while (j < list.length) {
      const tail = available - remaining
      if (tail >= 0 && tail >= shortest[tail % 4]) break
      const rest = list[j]
      if (!rest?.data.freeRest || !freeRest(source, rest)) {
        if (tail >= 0) unspellable()
        occupied()
      }
      consume(rest, rest.end)
    }
    const used = Math.min(available, remaining)
    remaining -= used
    if ((tied || remaining) && list[j - 1].item !== items.at(-1)) marked()
    if (used === original && tied === !!remaining) continue

    // At an existing bar boundary just add or remove the outgoing tie.
    // Leave all other notes, articulation anchors and spacing intact.
    if (used === original) {
      const last = list[lastNote - 1]
      patches.push({ start: last.end, end, text: signs(source, last, marks, !!remaining) })
      continue
    }
    for (let n = from + Number(used > 0); n < lastNote; n++) if (!plain(list[n])) marked()
    const words = []
    const values = spell(used, onset)
    for (const [part, value] of values.entries()) {
      const tie = part + 1 < values.length || remaining > 0
      if (!part && original) {
        words.push(source.slice(entry.start, entry.durationAt) + value + signs(source, entry, marks, tie))
      } else {
        words.push(continuation + value + (tie ? '~' : ''))
      }
    }
    const whole = !used && !simultaneous && entry.data.bar !== '0' && entry.item === items[0] &&
      list[j - 1].item === items.at(-1)
    const rests = silence(available - used, onset + used, whole, spell)
    if (rests) words.push(rests)
    let text = words.join(' ')
    if (/[A-Za-z]$/.test(text) && /^[A-Za-z_]/.test(source.slice(end, end + 1))) text += ' '
    patches.push({ start: entry.start, end, text })
  }
  return { source: patchRange(source, patches), focus: result }
}

module.exports = { editTiedDuration }
