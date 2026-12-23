'use strict'

const { EngineError } = require('./engine-process.cjs')
const { ticks, timed, bounds, withBreath, padding, speller } = require('./rhythm.cjs')
const { editBeams } = require('./beams.cjs')
const { branch } = require('./voices.cjs')

function invalid(message) { throw new EngineError('invalid_edit', message) }
function unsupported(message) { throw new EngineError('unsupported_edit', message) }
function incompatible() { unsupported('This ratio does not fit the selected note values.') }
function occupied() { unsupported('A longer group needs unmarked rests immediately afterwards.') }
function conflict() { unsupported('Changing this rhythm would affect another voice.') }

function sounds(item) {
  const notes = item.notes ?? (item.pitch ? [item] : [])
  return notes.map(({ pitch: { step, alter, octave } }) =>
    12 * octave + [0, 2, 4, 5, 7, 9, 11]['cdefgab'.indexOf(step)] + alter)
}

// Dynamics and pedal affect the whole staff, and a repeated pitch can cut a held
// MIDI note short. Compare both timelines in performed time.
function checkVoices(model, staffModel, selected, { actual, normal }, finish) {
  const first = selected[0], last = selected.at(-1)
  if (model === staffModel || finish === last.finish) return
  const { stream, bar } = first.data
  const i = model.measures.findIndex(m => m.label === bar)
  const group = staffModel.measures[i].bars[stream].items[0]
  if (group.type !== 'sim') return
  const shared = selected.some((e, j) => e.post.some(m => m.kind === 'hairpin' ||
    (j && m.kind === 'dynamic') || (m.kind === 'command' && ['sustainOn', 'sustainOff'].includes(m.name))))
  const limit = Math.max(last.finish, finish)
  let written = 0
  const next = selected.map(e => {
    const onset = first.onset + written * normal / actual
    written += ticks(e.data.duration)
    return { onset, finish: first.onset + written * normal / actual }
  })
  for (const seq of group.items) {
    if (seq.type !== 'seq' || seq.items === model.measures[i].bars[stream].items) continue
    const other = branch(seq.items)
    if (!other) conflict()
    const leaves = other.rows.filter(row => timed.has(row.item.type))
    const parts = other.events.map((e, j) => ({ ...e, pitches: sounds(leaves[j].item) }))
    if (shared && parts.some(e => e.pitches.length && e.onset < limit && e.finish > first.onset)) conflict()
    for (const timeline of [selected, next]) {
      let n = 0
      for (const [j, e] of timeline.entries()) {
        while (parts[n]?.finish <= e.onset) n++
        const pitches = sounds(selected[j].item)
        for (let k = n; k < parts.length && parts[k].onset < e.finish; k++)
          if (parts[k].pitches.some(p => pitches.includes(p))) conflict()
      }
    }
  }
}

// Keep the exact member text and spacing. The parser attaches a breath printed
// after the closing brace to the note; added padding must follow it.
function envelope(source, selected, group, marks) {
  const first = selected[0], last = selected.at(-1)
  const lastEnd = marks(source, last).end
  const outside = last.trailingCommand && (!group || /^[ \t]*\}/.test(source.slice(lastEnd)))
  const member = (s, event) => {
    if (event === last && outside) return { end: lastEnd }
    return { end: withBreath(s, event, marks(s, event).end) }
  }
  let start = first.start, close = member(source, last).end
  const bodyEnd = close
  if (group) {
    const wrapper = bounds(source, selected, member)
    start = wrapper.start
    close = wrapper.end
  } else {
    for (let j = 1; j < selected.length; j++) {
      const { end } = member(source, selected[j - 1])
      if (end > selected[j].start || !/^[ \t]*$/.test(source.slice(end, selected[j].start)))
        unsupported('Edit this tuplet in score.ly.')
    }
  }
  const end = outside ? withBreath(source, last, close) : close
  return { start, bodyEnd, close, end }
}

function regroupTuplet({ source, model, staffModel = model, events, selected, change, focus, marks, priorSpan, checkPhrase, separateCommand }) {
  const { actual, normal } = change
  const plain = actual === 1 && normal === 1
  if (!plain && (!Number.isSafeInteger(actual) || actual < 2 || actual > 128 ||
      !Number.isSafeInteger(normal) || normal < 1 || normal > 128 || actual === normal))
    invalid('Choose a valid tuplet ratio.')
  const first = selected[0], last = selected.at(-1)
  if (!first || selected.some((e, j) => e.data.bar !== first.data.bar || e.data.stream !== first.data.stream ||
      e.data.voice !== first.data.voice || events[first.data.index + j]?.start !== e.start))
    unsupported('Keep the selection in one bar and voice.')
  const group = first.data.tuplet
  if (group ? group.index !== 0 || group.count !== selected.length ||
      selected.some((e, j) => e.data.tuplet?.start !== group.start || e.data.tuplet.index !== j)
    : selected.some(e => e.data.tuplet)) unsupported('Select the entire tuplet.')
  if (plain && !group) invalid('Select a note or rest inside a tuplet.')
  if (!group && selected.length < 2) invalid('Select at least two notes or rests.')
  if (group?.actual === actual && group.normal === normal) return { source, focus }
  if (selected.some(e => e.grace || e.data.fullRest)) unsupported('Edit this tuplet in score.ly.')

  // Scale the written sum once, never the individual performed notes.
  // The number of notes can differ from the ratio in a mixed-value group.
  const total = selected.reduce((sum, e) => sum + ticks(e.data.duration), 0)
  const finish = first.onset + total * normal / actual
  if (![first.onset, last.finish, finish].every(Number.isSafeInteger)) incompatible()
  checkVoices(model, staffModel, selected, change, finish)
  checkPhrase(selected, true)
  if (['tie', 'slur', 'phrasing_slur', 'hairpin', 'trillSpan', 'pedal'].some(kind => priorSpan(model, focus, kind)))
    unsupported('Select the entire phrase including its end.')
  editBeams({ source, events, selected, change: { operation: 'unbeam' }, marks })
  const frame = envelope(source, selected, group, marks)
  let end = frame.end, until = last.finish
  for (let j = last.data.index + 1; until < finish; j++) {
    const rest = events[j]
    if (rest?.item.type !== 'rest' || rest.data.tuplet || rest.post.length || rest.trailingCommand ||
        rest.onset !== until || end > rest.start || !/^[ \t]*$/.test(source.slice(end, rest.start))) occupied()
    until = rest.finish
    end = rest.end
  }
  const length = until - finish
  // Dotted 128ths can leave a duration off the ordinary 128th-note grid.
  const fill = finish % 4 || length % 4
    ? speller(length, incompatible)(length, finish).map(d => ' r' + d).join('')
    : padding(finish, length)
  const body = source.slice(first.start, frame.bodyEnd)
  const ratio = actual + '/' + normal
  let music = body
  if (!plain) {
    if (group) {
      // Only the already verified wrapper can contain the ratio to change.
      const open = source.slice(frame.start, first.start).replace(/\d+\/\d+/, ratio)
      music = open + source.slice(first.start, frame.close)
    } else music = '\\tuplet ' + ratio + ' { ' + body + ' }'
  }
  const text = separateCommand(source, frame.start, end, music + source.slice(frame.close, frame.end) + fill)
  return { source: source.slice(0, frame.start) + text + source.slice(end), focus }
}

module.exports = { regroupTuplet }
