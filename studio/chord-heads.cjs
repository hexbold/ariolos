'use strict'

const { EngineError } = require('./engine-process.cjs')

function spaces(source, at) {
  while (source[at] === ' ' || source[at] === '\t') at++
  return at
}

// parse --full locates /notes/N, not the signs in note.post. Match them in parser
// order from that head; the event reader checks the next head or closing bracket.
function readHead(source, at, pitch, note) {
  if (!Number.isSafeInteger(at) || at < 0 || !pitch) return
  const suffix = note.accidental === 'force' ? '!' : note.accidental === 'cautionary' ? '?' : ''
  if ((note.accidental && !suffix) || !source.startsWith(pitch + suffix, at)) return
  let end = at + pitch.length + suffix.length
  const token = { at, fingering: '', tied: false }
  for (const mark of note.post || []) {
    const start = spaces(source, end)
    const direction = mark.dir === 'up' ? '^' : mark.dir === 'down' ? '_' : '-'
    if (mark.dir && direction === '-') return
    // A neutral tie can be written either ~ or -~.
    const plainTie = mark.kind === 'tie' && !mark.dir && source[start] === '~'
    if (!plainTie && source[start] !== direction) return
    const sign = plainTie ? start : spaces(source, start + 1)
    end = sign + 1
    if (mark.kind === 'tie' && !token.tied && source[sign] === '~') {
      token.tied = true
      token.tie = { start, end }
    } else if (mark.kind === 'fingering' && !token.fingering && /^[0-5]$/.test(mark.value) &&
        source[sign] === String(mark.value) && !/[0-9]/.test(source[end])) {
      token.fingering = source[sign]
      token.finger = { start, end }
    } else return
  }
  token.text = source.slice(at, end)
  return token
}

function selected(source, event, head) {
  const token = event.tokens[head]
  if (event.item.type !== 'chord' || !Number.isSafeInteger(head) || !token)
    throw new EngineError('invalid_edit', 'Select a chord tone.')
  if (!source.startsWith(token.text, token.at))
    throw new EngineError('unsupported_edit', 'This chord has changed. Select the note again.')
  return token
}

// Removing a sign or octave mark may join pitch names (e.g. <c-1f>
// would turn into a single C-flat). Preserve the boundary on either side.
function separate(source, start, end, text) {
  const gap = (left, right) => /[a-gs]$/.test(left) && /^[a-g]/.test(right) ? ' ' : ''
  const left = source[start - 1] || '', right = source[end] || ''
  return text ? gap(left, text) + text + gap(text, right) : gap(left, right)
}

function remove(source, { start, end }) {
  return source.slice(0, start) + separate(source, start, end, '') + source.slice(end)
}

function append(source, token, sign) {
  const at = token.at + token.text.length
  return source.slice(0, at) + sign + source.slice(at)
}

function setHeadFingering(source, event, head, value) {
  const token = selected(source, event, head)
  if (typeof value !== 'string' || !/^[0-5]?$/.test(value))
    throw new EngineError('invalid_edit', 'Choose a fingering from 0 to 5.')
  if (value === token.fingering) return source
  if (!value) return remove(source, token.finger)
  if (!token.finger) return append(source, token, '-' + value)
  // Replacing only the digit retains direction, spacing and order with ties.
  const end = token.finger.end
  return source.slice(0, end - 1) + value + source.slice(end)
}

// A caller may explicitly continue a single tone into a free rest.
// For an existing destination require a unique match in the same voice.
function toggleHeadTie(source, event, head, target, continueRest = false) {
  const token = selected(source, event, head)
  if (event.data.tied)
    throw new EngineError('unsupported_edit', 'Remove the whole-chord tie first.')
  const pitch = event.data.pitches[head]
  const unique = data => data.pitches.filter(p => p === pitch).length === 1
  if (!target || target.start < event.end || target.data.stream !== event.data.stream ||
      target.data.voice !== event.data.voice ||
      target.data.index !== (target.data.bar === event.data.bar ? event.data.index + 1 : 0) ||
      !unique(event.data) || (continueRest
        ? !target.data.freeRest || target.tokens.length || event.tokens.some(t => t.tied)
        : !unique(target.data)))
    throw new EngineError('unsupported_edit', 'Tie to a single matching pitch in the next note or chord.')
  return token.tie ? remove(source, token.tie) : append(source, token, '~')
}

module.exports = { readHead, setHeadFingering, toggleHeadTie, separate }
