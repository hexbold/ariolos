'use strict'

const { EngineError } = require('./engine-process.cjs')
const { SOURCE_BYTES } = require('./engine.cjs')
const { restFor } = require('./append-bar.cjs')
const { speller, writtenDuration, eventTicks } = require('./rhythm.cjs')

function unsupported() {
  throw new EngineError('unsupported_edit', 'Edit this passage in score.ly before rebarring.')
}

// The tie of a split note plays its full length, overriding these gates. Other
// common articulations can stay on the attack.
const shortened = new Set(['staccato', 'staccatissimo', 'marcato', 'portato'])
const ordinary = new Set(['accent', 'tenuto', 'stopped', 'espressivo', 'upbow', 'downbow',
  'flageolet', 'open', 'halfopen', 'snappizzicato', 'thumb'])
// These staff instructions change native playback over a span of time.
const tempoWords = new Set(['rit', 'ritard', 'ritardando', 'riten', 'ritenuto', 'rall', 'rallent',
  'rallentando', 'accel', 'accelerando', 'allarg', 'allargando', 'stringendo', 'stretto',
  'smorz', 'smorzando', 'morendo', 'calando', 'perdendosi'])

// Only the caller's checked span carries marks across a barline, keeping spelling,
// order, directions and spacing. A final neutral tie goes on the last fragment.
function readMarks(source, event, markedEnd) {
  const { end, post, data, onsetMarks = '' } = event
  const count = post.length - Number(!!data.tied)
  if (typeof onsetMarks !== 'string' || end + onsetMarks.length > markedEnd ||
      !source.startsWith(onsetMarks, end) || (count > 0) !== !!onsetMarks ||
      count !== (data.postMarks?.length ?? 0)) unsupported()
  const tie = source.slice(end + onsetMarks.length, markedEnd)
  if (data.tied ? post[count].kind !== 'tie' || post[count].dir || !/^[ \t]*-?~$/.test(tie) : tie !== '') unsupported()
  let short = false
  for (let i = 0; i < count; i++) {
    const { kind, name, value } = post[i], slot = data.postMarks[i]
    // The caller verifies both ends of each span in the complete score.
    if (kind === 'hairpin' && ['<', '>', '!'].includes(value)) continue
    if (kind === 'slur' || kind === 'phrasing_slur') {
      if (value !== '(' && value !== ')') unsupported()
      continue
    }
    if (slot?.kind !== kind) unsupported()
    if (kind === 'articulation') {
      if (shortened.has(name)) short = true
      else if (!ordinary.has(name)) unsupported()
    } else if (kind === 'fingering') {
      if (event.item.type !== 'note') unsupported()
    } else if (kind === 'text') {
      if (slot.value.toLowerCase().split(/[^a-z]+/).some(word => tempoWords.has(word))) unsupported()
    } else if (kind !== 'dynamic') unsupported()
  }
  return { onsetMarks, tie, short }
}

// Check every source token again before discarding the old bar boundaries.
// The caller checks the variable wrappers and any text outside these events.
function read(source, event, previousEnd) {
  if (!event?.item || !event.data || !Array.isArray(event.tokens) || !Array.isArray(event.post)) unsupported()
  const { item, data, tokens, post, start, headEnd, durationAt, end, markedEnd = end } = event
  const rest = item.type === 'rest' || item.type === 'mrest'
  if ((!rest && !['note', 'chord'].includes(item.type)) || item.position || item.tremolo !== undefined ||
      data.voice || data.voiceCount || data.tuplet || event.grace || data.grace || event.trailingCommand || data.tremolo ||
      data.beam || (rest && post.length) || item.notes?.some(note => note.post?.length)) unsupported()
  if (![start, headEnd, durationAt, end, markedEnd].every(Number.isSafeInteger) ||
      start < 0 || headEnd <= start || durationAt < headEnd || end <= durationAt ||
      markedEnd < end || markedEnd > source.length ||
      (previousEnd != null && (previousEnd > start || !/^[ \t]*$/.test(source.slice(previousEnd, start)))) ||
      !/^[ \t]*$/.test(source.slice(headEnd, durationAt))) unsupported()
  const written = writtenDuration(item)
  if (!written || (data.duration !== written.duration &&
      !(written.duration.endsWith('/1') && data.duration === written.duration.slice(0, -2))) ||
      source.slice(durationAt, end) !== data.duration || data.durationTicks !== written.durationTicks) unsupported()
  const signs = readMarks(source, event, markedEnd)
  if (rest) {
    if (tokens.length || source.slice(start, headEnd) !== (item.type === 'rest' ? 'r' : 'R')) unsupported()
    return { duration: eventTicks(data), rest: true }
  }

  const chord = item.type === 'chord'
  if (!tokens.length || tokens.length !== data.pitches?.length ||
      tokens.length !== (chord ? item.notes?.length : 1)) unsupported()
  let at = start
  if (chord && source[at++] !== '<') unsupported()
  for (const [i, token] of tokens.entries()) {
    const pitch = data.pitches[i]
    if (token.tied || token.fingering || !Number.isSafeInteger(token.at) || token.at < at ||
        !/^[a-g](?:s{1,2}|f{1,2})?(?:'{1,6}|,{1,3})?$/.test(pitch) ||
        !['', '!', '?'].includes(token.suffix) || token.text !== pitch + token.suffix ||
        !/^[ \t]*$/.test(source.slice(at, token.at)) || !source.startsWith(token.text, token.at)) unsupported()
    at = token.at + token.text.length
  }
  if (chord ? source[headEnd - 1] !== '>' || at >= headEnd || !/^[ \t]*$/.test(source.slice(at, headEnd - 1))
    : at !== headEnd) unsupported()
  const head = source.slice(start, durationAt)
  // Forced and cautionary accidentals belong to the attack only.
  return { duration: eventTicks(data), head, continuation: head.replace(/[!?]/g, ''), ...signs, pitches: data.pitches }
}

function rebarVoice({ source, bars, length, trimEnd = false }) {
  if (typeof source !== 'string' || !Array.isArray(bars) || typeof trimEnd !== 'boolean' ||
      !Number.isSafeInteger(length) || length < 4 || length > 256 * 512 || length % 4) unsupported()
  let num = length, den = 512
  while (den > 1 && num % 2 === 0) { num /= 2; den /= 2 }
  const silence = restFor(num + '/' + den)
  const notes = [], positions = []
  let total = 0, soundingEnd = 0
  for (const [bar, events] of bars.entries()) {
    if (!Array.isArray(events) || !events.length) unsupported()
    positions.push(Array(events.length).fill(null))
    let previousEnd
    for (const [index, event] of events.entries()) {
      const note = read(source, event, previousEnd)
      previousEnd = event.markedEnd ?? event.end
      const previous = notes.at(-1)
      if (previous?.tie) {
        const pitches = new Set(note.pitches)
        if (note.rest || previous.pitches.length !== pitches.size || note.pitches.length !== pitches.size ||
            previous.pitches.some(p => !pitches.has(p))) unsupported()
      }
      notes.push({ ...note, bar, index })
      total += note.duration
      if (!note.rest) soundingEnd = total
    }
  }
  if (notes.at(-1)?.tie) unsupported()

  // Clip only trailing silence beyond the last bar needed for a sounding
  // note. Surviving rests still have an address, even in a collapsed bar.
  const count = Math.ceil((trimEnd ? soundingEnd : total) / length)
  // Even the shortest valid measure definition takes at least eight bytes.
  if (count * 8 > SOURCE_BYTES) unsupported()
  const spell = speller(length, unsupported), music = []
  let ties = 0, cursor = 0, used = 0, bytes = 0
  for (let bar = 0; bar < count; bar++) {
    const pieces = []
    let offset = 0, silent = true
    while (offset < length) {
      const note = notes[cursor] || { rest: true, duration: length - offset }
      const amount = Math.min(note.duration - used, length - offset)
      const first = !used, last = used + amount === note.duration
      pieces.push({ note, amount, offset, first, last })
      if (!note.rest) silent = false
      offset += amount
      used += amount
      if (last) { cursor++; used = 0 }
    }
    const words = []
    for (const { note, amount, offset, first, last } of pieces) {
      if (first && note.bar !== undefined) positions[note.bar][note.index] = { bar, index: words.length }
      if (silent) continue
      const parts = spell(amount, offset)
      for (const [j, value] of parts.entries()) {
        const onset = !note.rest && first && !j
        const head = note.rest ? 'r' : onset ? note.head : note.continuation
        const split = !note.rest && (!last || j !== parts.length - 1)
        if (split && note.short) unsupported()
        if (split) ties++
        const token = head + value + (onset ? note.onsetMarks : '') + (split ? '~' : note.tie || '')
        bytes += Buffer.byteLength(token) + 1
        if (bytes > SOURCE_BYTES) unsupported()
        words.push(token)
      }
    }
    music.push(silent ? silence : words.join(' '))
  }
  return { music, positions, ties }
}

module.exports = { rebarVoice }
