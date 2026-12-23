'use strict'

// Edits splice only parser-matched tokens of a validated snapshot. The caller
// checks and engraves the result before writing it.
const { EngineError } = require('./engine-process.cjs')
const { SOURCE_BYTES, parseScore } = require('./engine.cjs')
const rhythm = require('./rhythm.cjs')
const { localEdit, musicForReading, readVoicesInBar, readableVoiceItems, editVoices, checkVoicePlayback, projectVoice } = require('./voices.cjs')
const { readHead, setHeadFingering, toggleHeadTie, separate } = require('./chord-heads.cjs')
const { accidental } = require('./accidentals.cjs')
const { tieChain } = require('./tie-chain.cjs')
const { editCommonTies, tieHeads, completeChord } = require('./common-ties.cjs')
const { editTiedDuration } = require('./tied-duration.cjs')
const { editTiedChord } = require('./tied-chords.cjs')
const { editBeams } = require('./beams.cjs')
const { editHarmony, harmonySlot } = require('./harmony.cjs')
const { editText, textSlot } = require('./note-text.cjs')
const { linearAssemblies } = require('./assembly.cjs')
const { repeatAssemblies } = require('./repeat-assemblies.cjs')
const { clefMap, editClef, canSetClefs } = require('./clefs.cjs')
const { tempoTimeline, eventTempo, editTempo, beatItems } = require('./tempo.cjs')
const { keyChanges, editKeyChange } = require('./key-change.cjs')
const { meterChanges, editMeterChange } = require('./meter-change.cjs')
const { pickupInfo, editPickup } = require('./pickup.cjs')
const { rehearsalMap, editRehearsal } = require('./rehearsal.cjs')
const { barlineMap, editBarline } = require('./barlines.cjs')
const { repeatMap, editRepeat, checkRepeatMusic } = require('./repeats.cjs')
const { rebarScore } = require('./rebar-score.cjs')
const { ornamentAt, editOrnament } = require('./ornament-notes.cjs')
const { playingSpanEdits } = require('./playing-spans.cjs')
const { editPhrasing } = require('./phrasing.cjs')
const { graceAt, graceLimit, editGrace, editVoiceGrace, guardVoicePitches } = require('./graces.cjs')
const { editRestInput } = require('./rest-input.cjs')
const { carryInput } = require('./carry-input.cjs')
const { lyricMap, editLyrics, sungNotes } = require('./lyrics.cjs')
const { articulations, articulationToken, readArticulation, toggleArticulations } = require('./expressions.cjs')
const { durations, ticks, padding, timed } = rhythm

const dynamics = new Set('ppppp pppp ppp pp p mp mf f ff fff ffff fffff fp sf sfz sff sfp sp spp fz rfz n'.split(' '))
const fingerings = new Set(['0', '1', '2', '3', '4', '5'])
const ornaments = new Set(['arpeggio', 'laissezVibrer', 'tremolo'])
const spanCommands = new Map([
  ['sustainOn', ['pedal', '(']], ['sustainOff', ['pedal', ')']],
  ['startTrillSpan', ['trillSpan', '(']], ['stopTrillSpan', ['trillSpan', ')']],
])
const noteNames = 'c d e f g a b'.split(' ')
const sharpNames = 'c cs d ds e f fs g gs a as b'.split(' ')
const flatNames = 'c df d ef e f gf g af a bf b'.split(' ')

function invalid(message) { throw new EngineError('invalid_edit', message) }
function unsupported(message) { throw new EngineError('unsupported_edit', message) }

function octaveMarks(octave) {
  return octave >= 3 ? "'".repeat(octave - 3) : ','.repeat(3 - octave)
}
function pitchName({ step, alter, octave }) {
  return step + (alter >= 0 ? 's' : 'f').repeat(Math.abs(alter)) + octaveMarks(octave)
}
function checkPitch(pitch) {
  if (typeof pitch !== 'string' || !/^[a-g](?:s{1,2}|f{1,2})?(?:'{0,6}|,{1,3})$/.test(pitch))
    invalid("Use an absolute English pitch such as c', fs' or bf.")
  return pitch
}
function transpose({ step, alter, octave }, change) {
  if (change === 12 || change === -12) return pitchName({ step, alter, octave: octave + change / 12 })
  if (change !== 1 && change !== -1) invalid('Move the note by a semitone or octave.')
  const target = 12 * octave + [0, 2, 4, 5, 7, 9, 11][noteNames.indexOf(step)] + alter + change
  const names = change > 0 ? sharpNames : flatNames
  return names[(target % 12 + 12) % 12] + octaveMarks(Math.floor(target / 12))
}

async function parse(source, signal) {
  if (typeof source !== 'string' || !source.isWellFormed() || Buffer.byteLength(source) > SOURCE_BYTES)
    invalid('Expected a UTF-8 score of at most 4 MiB.')
  const { model, positions } = await parseScore(source, { signal })
  if (!model?.measures || !Array.isArray(positions))
    throw new EngineError('engine_protocol', 'Expected a score with source positions.')

  // Parser offsets and engraver columns count code points. Convert once, in order.
  const locations = new Map()
  let at = 0, offset = 0, line = 1, lineStart = 0
  for (const [pointer, position] of positions.sort((a, b) => a[1] - b[1])) {
    while (offset < position && at < source.length) {
      if (source[at] === '\n') { line++; lineStart = offset + 1 }
      at += source.codePointAt(at) > 0xffff ? 2 : 1
      offset++
    }
    if (offset === position) locations.set(pointer, { at, line, col: offset - lineStart })
  }
  return { model, locations }
}

function setting(context, item) {
  if (item.type === 'clef') context.clef = item.value
  if (item.type === 'key') context.key = item
  if (item.type === 'ottava') context.ottava = item.value
}

// Only infer staff positions in linear assemblies. Unknown voices, repeated
// references or nested changes must not be interpreted as a guessed clef.
function contexts(model) {
  const bars = new Map(model.measures.map(m => [m.label, m.bars]))
  const settings = new Map()
  const linear = new Set(['clef', 'key', 'time', 'tempo', 'partial', 'bar_ref', 'barcheck', 'barline', 'ottava', 'comment', 'mark'])
  for (const assignment of model.tail) {
    // Staff position follows the written music, not the playback passes.
    // Walk one level of volta and its endings once, in printed order.
    const items = assignment.value?.items?.flatMap(item =>
      item.type === 'repeat' && item.kind === 'volta' && item.music?.type === 'seq' &&
      (item.alternatives || []).every(a => a.type === 'seq')
        ? [...item.music.items, ...(item.alternatives || []).flatMap(a => a.items)] : [item])
    if (assignment.type !== 'assign' || !items?.every(i => linear.has(i.type) ||
        (i.type === 'verbatim' && ['time', 'mark', 'section_label'].includes(i.kind)))) continue
    const context = {}
    for (const item of items) {
      setting(context, item)
      if (item.type !== 'bar_ref') continue
      const id = item.stream + '.' + item.label
      settings.set(id, settings.has(id) ? { ambiguous: true } : { ...context })
      const contents = bars.get(item.label)?.[item.stream]?.items || []
      for (const child of rhythm.flatten(contents, { tupletGraces: true })?.map(row => row.item) || contents) {
        const voices = child.type === 'sim' && child.items.every(seq => seq.type === 'voice_sep' ||
          (seq.type === 'seq' && readableVoiceItems(seq.items)))
        if (!voices && child.type !== 'grace' && (child.items || child.music)) context.clef = null
        setting(context, child)
      }
    }
  }
  return settings
}

function afterSpaces(source, at) {
  while (source[at] === ' ' || source[at] === '\t') at++
  return at
}

function eventAt(source, locations, pointer, item, id, context) {
  const location = locations.get(pointer)
  const written = rhythm.writtenDuration(item)
  if (!location || item.position || !written || (written.durationTicks && id.tuplet)) return
  let { duration } = written
  const notes = item.notes || (item.type === 'note' ? [item] : [])
  const pitches = notes.map(note => pitchName(note.pitch))
  const tokens = []
  let start = location.at, at = start
  if (item.type === 'chord') {
    while (start && /[ \t]/.test(source[start - 1])) start--
    if (source[--start] !== '<') return
  }
  for (const [i, note] of notes.entries()) {
    if (item.type === 'chord' && locations.get(pointer + '/notes/' + i)?.at !== at) return
    const suffix = note.accidental === 'force' ? '!' : note.accidental === 'cautionary' ? '?' : ''
    const token = item.type === 'chord' ? readHead(source, at, pitches[i], note) : { at, text: pitches[i] + suffix }
    if (!token || !source.startsWith(token.text, at)) return
    tokens.push({ ...token, suffix })
    at = afterSpaces(source, at + token.text.length)
  }
  if (item.type === 'chord') {
    if (source[at++] !== '>') return
  } else if (!notes.length) {
    if (source[at++] !== (item.type === 'mrest' ? 'R' : 'r')) return
  } else at = start + tokens[0].text.length
  const durationAt = afterSpaces(source, at)
  if (duration.endsWith('/1') && !source.startsWith(duration, durationAt)) duration = duration.slice(0, -2)
  if (!source.startsWith(duration, durationAt)) return
  const suffix = ornamentAt({ source, at: durationAt + duration.length, item })
  if (!suffix) return
  const { end, tremolo } = suffix
  const post = item.post || []
  const dynamic = post.find(m => m.kind === 'dynamic')?.value || ''
  const articulation = articulations.get(post.find(m => m.kind === 'articulation' && articulations.has(m.name))?.name) || ''
  // The engraver numbers ties (/tN) and beams separately. Preserve all
  // remaining /mN slots, including unsupported symbols, in parser order.
  const slots = tokens.flatMap((note, head) => note.fingering ? [{ kind: 'fingering', value: note.fingering, head }] : [])
  if (id.alternating) slots.unshift({ kind: 'alternating', value: id.alternating.value })
  if (tremolo) slots.unshift({ kind: 'tremolo', value: tremolo })
  slots.push(...post.filter(m => m.kind !== 'tie' && m.kind !== 'beam' && !(m.kind === 'command' && m.name === 'noBeam')))
  const postMarks = slots.map(mark => {
    const { kind, value, name, head } = mark
    if (kind === 'text') return textSlot(mark)
    if (kind === 'markup') return harmonySlot(mark)
    if (kind === 'alternating' || kind === 'tremolo' || kind === 'slur') return { kind, value }
    if (kind === 'phrasing_slur') return { kind: 'phraseSlur', value }
    if (kind === 'command') {
      if (['arpeggio', 'laissezVibrer', 'glissando'].includes(name)) return { kind: name, value: name }
      const span = spanCommands.get(name)
      if (span) return { kind: span[0], value: span[1] }
    }
    if (head != null) return { kind, value, head }
    if (kind === 'dynamic' && dynamics.has(value)) return { kind, value }
    if (kind === 'articulation' && articulations.has(name)) return { kind, value: articulations.get(name) }
    if (kind === 'fingering' && fingerings.has(String(value))) return { kind, value: String(value) }
    return null
  })
  const fingering = postMarks.find(m => m?.kind === 'fingering' && m.head == null)?.value || ''
  const data = {
    ...id, pitches, duration, dynamic, articulation, fingering, postMarks, tied: post.some(mark => mark.kind === 'tie'),
    // Use the engraver's /mN order. A chord digit belongs to its own
    // head and can have a different placement from the next digit.
    ...(slots.some(m => m.kind === 'articulation' || m.kind === 'fingering') && {
      markDirections: slots.map(m => m.head == null ? m.dir || 'auto' :
        item.notes[m.head].post.find(p => p.kind === 'fingering')?.dir || 'auto'),
    }),
    chord: item.type === 'chord', fullRest: item.type === 'mrest', tremolo,
    ...(written.durationTicks ? { durationTicks: written.durationTicks } : {}),
    beam: post.find(m => m.kind === 'beam')?.value || (post.some(m => m.name === 'noBeam') ? 'off' : ''),
    headMarks: tokens.map(token => ({ fingering: token.fingering || '', tied: !!token.tied, suffix: token.suffix })),
    line: location.line, col: location.col,
    clef: context.ottava ? null : context.clef ?? null, key: context.key ?? null,
  }
  return { data, item, start, tokens, headEnd: at, durationAt, end, post, slots }
}

function eventsInBar(source, locations, measure, stream, bar, context, inlineTempo = false, tupletGraces = false) {
  const raw = measure.bars[stream]?.items
  const items = rhythm.flatten(raw, { tupletGraces }) ?? (inlineTempo && beatItems(raw)
    ? raw.map((item, k) => ({ item, path: '/items/' + k })) : null)
  if (measure.bars[stream]?.mode === 'drum' || !items) return []
  const events = []
  const timing = []
  const limited = tupletGraces && items.some(row => row.tuplet && row.graceGroup)
  let graceCount = 0, hiddenStart = false
  for (const { item, path, tuplet, trailingCommand, graceGroup } of items) {
    setting(context, item)
    if (!timed.has(item.type)) continue
    const id = { stream, bar: measure.label, index: events.length }
    if (tuplet) id.tuplet = tuplet
    if (item.alternating) id.alternating = item.alternating
    const pointer = '/measures/' + bar + '/bars/' + stream + path
    const event = item.type !== 'skip' && eventAt(source, locations, pointer, item, id, context)
    if (graceGroup) {
      const group = graceAt({ source, locations, pointer: '/measures/' + bar + '/bars/' + stream + graceGroup.path,
        event, graceGroup })
      if (!group) return []
      event.grace = group
      event.data.grace = { kind: group.kind, notes: group.notes }
      graceCount += group.notes.length
    }
    if (event && limited) event.data.tupletGraces = true
    if (event && graceCount) event.data.engravingIndex = id.index + graceCount
    if (event && trailingCommand) {
      event.trailingCommand = trailingCommand
      if (['breathe', 'caesura'].includes(trailingCommand))
        event.data.postMarks.push({ kind: 'breath', value: trailingCommand })
    }
    // An unsupported event still takes its slot in the engraver's index.
    events.push(event)
    const spacer = item.type === 'skip' && !item.dur?.scale && durations.includes(String(item.dur?.base)) && (item.dur.dots || 0) <= 2
    // A tuplet can start on a hidden spacer. The first visible attack may identify
    // the group for inspection, but never stands in for the spacer in edits.
    if (!tuplet || tuplet.index === 0) hiddenStart = !!tuplet && spacer
    if (!spacer) {
      if (event && hiddenStart) event.data.tupletFromSpacer = true
      hiddenStart = false
    }
    timing.push(spacer ? { data: { tuplet, duration: String(item.dur.base) + '.'.repeat(item.dur.dots || 0) } } : event)
  }
  rhythm.setTimes(timing)
  for (const [j, e] of events.entries()) {
    if (e && j + 1 < events.length && !events[j + 1]) e.data.gapAfter = true
    if (e && !e.tokens.length && !e.post.length && !e.trailingCommand && !e.data.tuplet &&
        Number.isSafeInteger(e.onset)) {
      e.data.freeRest = true
      const next = events[j + 1], written = measure.bars[stream].items
      if (!j && e.item !== written[0]) e.data.restBarrierBefore = true
      if (j === events.length - 1 ? e.item !== written.at(-1)
        : !next || !/^\s*$/.test(source.slice(e.end, next.start))) e.data.restBarrierAfter = true
    }
  }
  return events
}

// A closing sign has its own source slot but the printed line is anchored
// to its opening sign. An implicit stop shares the dynamic's source range.
function sourceEnd(first, last, role, implicit = false) {
  const marks = last.sourceSpan?.marks
  const start = first?.sourceSpan?.marks?.find(m => m.role === role && m.edge === 'start')
  if (!start || !marks) return
  const i = marks.findIndex(m => implicit ? m.role === 'dynamic' : m.role === role && m.edge === 'end')
  if (i < 0) return
  if (implicit) marks.splice(i + 1, 0, { ...marks[i], role, edge: 'end', implicit: true })
  marks[implicit ? i + 1 : i].from = { bar: first.bar, index: first.index, markIndex: start.markIndex }
}

// Link only unambiguous spans in the same continuous voice. Both dynamics
// and hairpins can be attached to a printed rest, including a full measure.
function linkSpans(open, { data, post }) {
  const { bar, index, pitches } = data
  for (const role of ['slur', 'phraseSlur', 'trillSpan', 'pedal']) {
    const signs = data.postMarks.filter(m => m?.kind === role)
    if (!signs.length) continue
    const valid = pitches.length || role === 'pedal'
    const pair = valid && signs.length === 2 && signs[0].value === ')' && signs[1].value === '('
    const starts = valid && signs.length === 1 && signs[0].value === '('
    const ends = valid && signs.length === 1 && signs[0].value === ')'
    if (data.sourceSpan) {
      // Read-only slurs and trill lines may also meet at one beat. Link
      // those tokens for navigation without enabling edits on the pair.
      const lines = open.sourceLines ??= {}
      if (pair || ends) sourceEnd(lines[role], data, role)
      lines[role] = pair || starts ? data : null
    }
    const change = role === 'pedal' && !!open[role] && pair
    if (change || (ends && open[role])) {
      open[role][role + 'End'] = { bar, index }
      if (role === 'pedal') data.pedalStart = { bar: open[role].bar, index: open[role].index }
    }
    open[role] = change || starts ? data : null
  }
  if (data.drums) return
  const signs = post.filter(m => m.kind === 'hairpin' || m.kind === 'dynamic')
  if (!signs.length) return
  // At \f\> and \!\> the first sign closes the previous hairpin.
  // An opener must come last. Reversing the order changes playback.
  const pin = signs.at(-1)
  const starts = pin.kind === 'hairpin' && ['<', '>'].includes(pin.value)
  const stop = signs.some(m => m.kind === 'hairpin' && m.value === '!')
  if (signs.length > 2 || signs.length !== Number(!!data.dynamic) + Number(stop) + Number(starts)) {
    open.hairpin = null
    return
  }
  if (open.hairpin && (data.dynamic || stop)) {
    if (data.sourceSpan) sourceEnd(open.hairpin.start, data, 'hairpin', !stop)
    open.hairpin.start.hairpinEnd = { bar, index }
    open.hairpin.start.hairpinDirection = open.hairpin.direction
  }
  open.hairpin = starts && (!open.hairpin || data.dynamic || stop)
    ? { start: data, direction: pin.value === '<' ? 'crescendo' : 'decrescendo' } : null
}

// Both event readers have matched the original duration and each head at
// offsets converted to UTF-16. Keep the written duration before converting
// an alternating tremolo to performed time. Drum aliases use the raw token.
function sourceSpan(source, event) {
  const { start, durationAt, data, tokens, slots, grace } = event
  const heads = tokens.map(({ at, raw }, i) => [at, at + (raw ?? data.pitches[i]).length])
  const end = durationAt + data.duration.length
  const span = { start, end, heads }
  if (!grace && !data.postMarks.length && !event.post.length && !tokens.some(t => t.tie)) return span
  const signs = []
  if (grace) for (const [markIndex, { at }] of grace.tokens.entries()) {
    const { pitch, duration } = grace.notes[markIndex]
    signs.push({ start: at, end: afterSpaces(source, at + pitch.length) + duration.length, role: 'grace', markIndex })
  }
  for (const [markIndex, slot] of data.postMarks.entries()) {
    if (slot?.kind !== 'fingering' || slot.head == null) continue
    const finger = tokens[slot.head].finger
    if (finger) signs.push({ ...finger, role: 'fingering', markIndex, headIndex: slot.head })
  }
  if (!data.drums) for (const [headIndex, token] of tokens.entries()) {
    if (token.tie) signs.push({ ...token.tie, role: 'tie', headIndex })
  }
  if (data.tremolo && !data.drums) signs.push({ start: end, end: event.end, role: 'tremolo', markIndex: 0 })
  // The slot list excludes ties and beams and includes head fingerings
  // and implicit drum symbols. Use the actual parser mark to find /mN.
  const indices = new Map(slots.map((slot, i) => [slot, i]))
  const tail = marks(source, event, undefined, (mark, start, end) => {
    const markIndex = indices.get(mark)
    if (mark.kind === 'tie' && !data.drums) signs.push({ start, end, role: 'tie' })
    if (mark.kind === 'beam' && !data.drums)
      signs.push({ start, end, role: 'beam', edge: mark.value === '[' ? 'start' : 'end' })
    if (markIndex === undefined) return
    const slot = data.postMarks[markIndex]
    const role = mark.kind === 'hairpin' && !data.drums ? 'hairpin' : slot?.kind
    if (!role) return
    const sign = { start, end, role, markIndex }
    if (role === 'hairpin') sign.edge = mark.value === '!' ? 'end' : 'start'
    if (['slur', 'phraseSlur', 'trillSpan', 'pedal'].includes(role)) sign.edge = slot.value === '(' ? 'start' : 'end'
    signs.push(sign)
  })
  if (tail && data.postMarks.at(-1)?.kind === 'breath') {
    const at = afterSpaces(source, tail.end), token = '\\' + event.trailingCommand
    if (source.startsWith(token, at))
      signs.push({ start: at, end: at + token.length, role: 'breath', markIndex: data.postMarks.length - 1 })
  }
  if (signs.length) span.marks = signs.sort((a, b) => a.start - b.start)
  return span
}

// A missing entry can be a spacer, an unreadable token or a hidden
// endpoint. Only plain spacers let us keep spans on either side of a gap.
function plainSpacerGaps(events, items) {
  if (!events?.length) return false
  const rows = rhythm.flatten(items, { tupletGraces: true })?.filter(row => timed.has(row.item.type))
  return rows?.length === events.length && rows.every(({ item }, j) =>
    events[j] ? item.type !== 'skip' :
      item.type === 'skip' && !item.post?.length && !item.position && !!rhythm.writtenDuration(item))
}

async function listEvents(source, { signal, sourceSpans = false } = {}) {
  const { model, locations } = await parse(source, signal)
  const settings = contexts(model)
  const assemblies = linearAssemblies({ source, model, locations })
  const score = { source, model, locations, assemblies }
  const written = assemblies ? score : { ...score, assemblies: repeatAssemblies(score) }
  const clefs = clefMap(written, { sourceSpans })
  const tempi = tempoTimeline(written)
  const keys = keyChanges(written)
  const meters = meterChanges(written)
  const rehearsalSpans = sourceSpans ? new Map() : null
  const rehearsals = rehearsalMap(written, rehearsalSpans)
  const barlines = barlineMap(written)
  const repeats = repeatMap(score)
  let spans = new Map()
  const result = []
  for (const [i, measure] of model.measures.entries()) {
    const nextSpans = new Map()
    for (const stream of model.streams) {
      const context = settings.get(stream + '.' + measure.label) || {}
      const voices = readVoicesInBar({ source, model, locations, eventsInBar }, i, stream, context)
      for (const branch of voices || [{ measure, locations, voice: 1 }]) {
        const events = measure.bars[stream]?.mode === 'drum'
          ? require('./drum-edit.cjs').drumEvents({ source, locations: branch.locations, measure: branch.measure,
            stream, bar: i, context, dynamics, articulations })
          : branch.events ?? eventsInBar(source, branch.locations, branch.measure, stream, i, { ...context }, true, true)
        const channel = stream + '#' + branch.voice
        const readable = context.clef && events.length &&
          (events.every(Boolean) || plainSpacerGaps(events, branch.measure.bars[stream].items))
        let open = readable ? spans.get(channel) || {} : null
        for (const event of events) {
          if (!event) {
            // A spacer breaks the chain, including source links and
            // open lines carried from the previous measure.
            if (open) open = {}
            continue
          }
          const { data } = event
          if (data.tuplet && data.pitches.length) {
            const limit = graceLimit(data)
            if (limit < 16) data.graceLimit = limit
          }
          if (sourceSpans) data.sourceSpan = sourceSpan(source, event)
          if (Number.isFinite(event.onset)) data.onset = event.onset
          eventTempo(tempi?.get(data.bar), event)
          if (rehearsals.has(data.bar)) data.rehearsal = rehearsals.get(data.bar)
          if (barlines.has(data.bar)) data.barline = barlines.get(data.bar)
          if (repeats.has(data.bar)) data.repeat = repeats.get(data.bar)
          if (meters.has(data.bar)) data.meter = meters.get(data.bar)
          data.canSetKey = keys.size > 0
          data.canSetClef = canSetClefs(written, stream)
          if (keys.has(data.bar)) data.keyChange = keys.get(data.bar)
          if (!voices) {
            const clef = clefs.get(stream + '.' + data.bar + ':' + data.index)
            if (clef) {
              const { sourceSpan: command, ...info } = clef
              data.clefChange = info
              if (command && data.sourceSpan) data.sourceSpan.clef = command
            }
          }
          if (voices) {
            Object.assign(data, { voice: branch.voice, voiceCount: voices.length, voiceIndex: data.index })
            data.index += branch.offset
            if (data.tuplet) data.tuplet.start += branch.offset
            if (data.alternating) data.alternating.start += branch.offset
          }
          // Only the top staff prints the mark, but any extracted part
          // can inherit it. Retain the command from the full score.
          if (data.index === 0 && rehearsalSpans?.has(data.bar))
            data.sourceSpan.rehearsal = rehearsalSpans.get(data.bar)
          // The musical position lasts half the pair. Keep the written
          // subdivision in alternating.value for the stroke selector.
          if (data.alternating) data.duration = data.alternating.duration
          if (open) linkSpans(open, event)
          result.push(data)
        }
        if (open) nextSpans.set(channel, open)
      }
    }
    spans = nextSpans
  }
  // The pickup and its durations belong to the whole score. Send them once.
  if (result.length) {
    const pickup = pickupInfo(score)
    if (pickup) result[0].pickup = pickup
    const { hiddenRests } = require('./rest-visibility.cjs')
    const hidden = hiddenRests({ ...score, meters, visibleEvents: result })
    if (hidden.length) result[0].hiddenRests = hidden
  }
  // Send each verse once, with a small reference on each singable event.
  // A repeated copy of the complete text on every note grows quadratically.
  const lyrics = lyricMap(score, { sourceSpans })
  if (lyrics.size) {
    const lookup = new Map(result.map(data => [data.stream + '.' + data.bar + ':' + data.index, data]))
    for (const [stream, staff] of lyrics) {
      const slots = staff.slots.map(({ bar, index }) => lookup.get(stream + '.' + bar + ':' + index))
      if (!slots.length || slots.some(slot => !slot)) continue
      // Part extraction can renumber the engraver's lyric anchors. Keep
      // source offsets with the original note and verse, not with a page ID.
      if (sourceSpans) for (const { verse, name, items } of staff.verses) {
        for (const [i, item] of items.entries()) {
          if (!item.sourceSpan) continue
          const { sourceSpan: word, hyphenSpan, extenderSpan, ...printed } = item
          const list = (slots[i].sourceSpan.lyrics ??= [])
          list.push({ verse, name, slot: i, word,
            ...(hyphenSpan && { hyphen: hyphenSpan }), ...(extenderSpan && { extender: extenderSpan }) })
          items[i] = printed
        }
      }
      slots[0].lyrics = staff
      slots.forEach((slot, i) => { slot.lyricIndex = i })
    }
  }
  return result
}

// Walk the parser's post-events in order. Never search arbitrary bar text
// for a marking: directions and quoted labels can contain the same symbols.
function marks(source, event, stopAt, visit) {
  let end = event.end
  for (const mark of event.post) {
    const start = afterSpaces(source, end)
    const dir = mark.dir === 'up' ? '^' : mark.dir === 'down' ? '_' : '-'
    let token
    if (mark.kind === 'articulation') token = readArticulation(source, start, mark)
    else if (mark.kind === 'fingering' && source[start] === dir)
      token = source.slice(start, afterSpaces(source, start + 1)) + mark.value
    else if (mark.kind === 'text') {
      const quoted = /[-_^][ \t]*"(?:[^"\\\r\n]|\\.)*"/y
      quoted.lastIndex = start
      token = quoted.exec(source)?.[0]
    } else {
      const prefix = source[start] === dir ? (visit ? source.slice(start, afterSpaces(source, start + 1)) : dir) : ''
      if (mark.kind === 'dynamic' || mark.kind === 'hairpin') token = prefix + '\\' + mark.value
      if (mark.kind === 'markup' && mark.lily && (stopAt || visit || harmonySlot(mark))) token = prefix + mark.lily
      if (mark.kind === 'command' && (spanCommands.has(mark.name) ||
          ['noBeam', 'glissando', 'arpeggio', 'laissezVibrer'].includes(mark.name))) {
        const nameAt = prefix ? afterSpaces(source, start + 1) : start
        token = source.slice(start, nameAt) + '\\' + mark.name
      }
      if (mark.kind === 'beam') token = prefix + mark.value
      if (mark.kind === 'phrasing_slur') token = prefix + '\\' + mark.value
      if (mark.kind === 'slur') token = prefix + mark.value
      if (mark.kind === 'tie') token = source.slice(start, prefix ? afterSpaces(source, start + 1) : start) + '~'
    }
    if (!token || !source.startsWith(token, start)) {
      // Navigation may keep a verified prefix. Edits still reject the
      // entire operation instead of skipping an unknown source token.
      if (visit) return
      unsupported('Edit these combined markings in score.ly.')
    }
    end = start + token.length
    if (visit) visit(mark, start, end)
    if (mark === stopAt) return { start, end, token }
  }
  return { end }
}

function addressedMark(event, { action, markIndex }) {
  if (markIndex !== undefined) {
    if (!Number.isSafeInteger(markIndex) || event.data.postMarks[markIndex]?.kind !== action)
      invalid('Choose a single existing marking.')
    return event.slots[markIndex]
  }
  const matches = event.post.filter(mark => mark.kind === action)
  if (matches.length > 1 || (action === 'articulation' && matches.length && event.post.some(m => m.name === 'startTrillSpan')))
    unsupported('There is more than one such marking. Edit them in score.ly.')
  if (matches.length && !event.data.postMarks[event.slots.indexOf(matches[0])])
    unsupported('Edit these combined markings in score.ly.')
  return matches[0]
}

// A command must not absorb the following pitch or direction prefix, even
// after deleting the only separator between two compact tokens.
function separateCommand(source, start, end, token) {
  const joins = (left, right) => /[a-zA-Z]$/.test(left) && /^(?:[a-zA-Z_]|-_)/.test(right)
  const before = source[start - 1] || '', after = source.slice(end, end + 2)
  if (!token) return joins(before, after) ? ' ' : ''
  const unchangedPrefix = end > start && source[start] === token[0]
  return (!unchangedPrefix && joins(before, token) ? ' ' : '') + token + (joins(token, after) ? ' ' : '')
}

// A closing dynamic can also end a hairpin; keep that boundary when it is erased
// or moved. Never add a dynamic inside a span: the engine would end it there.
function dynamicBoundary(model, event, removing) {
  if (!priorSpan(model, event.data, 'hairpin')) return {}
  const pins = event.post.filter(mark => mark.kind === 'hairpin')
  const levels = event.post.filter(mark => mark.kind === 'dynamic')
  if (pins[0]?.value === '!' && (pins.length === 1 ||
      (pins.length === 2 && ['<', '>'].includes(pins[1].value))))
    return { closing: true, explicit: pins[0] }
  // At a shared point turn \f\> into \!\>, preserving the next opener.
  if (removing && levels.length === 1 && (!pins.length ||
      (pins.length === 1 && event.post.indexOf(levels[0]) < event.post.indexOf(pins[0]))))
    return { closing: true, stop: '\\!' }
  unsupported(removing ? 'Removing this dynamic would change a hairpin.' : 'Adding this dynamic would change a hairpin.')
}

function changeMark(source, event, change, model) {
  const { action, value } = change
  const dynamic = action === 'dynamic'
  const fingering = action === 'fingering'
  if (value !== '') {
    if (fingering && !fingerings.has(value)) invalid('Choose a fingering from 0 to 5.')
    if (!fingering && !(dynamic ? dynamics.has(value) : [...articulations.values()].includes(value)))
      invalid('Choose a supported dynamic or articulation.')
  }
  const mark = addressedMark(event, change)
  if (value === (mark ? event.data.postMarks[event.slots.indexOf(mark)].value : '')) return source
  const { stop = '', explicit } = dynamic && model && (!mark || !value) ? dynamicBoundary(model, event, !!mark) : {}
  const { start, end, token } = mark || explicit ? marks(source, event, mark || explicit)
    : { start: event.end, end: event.end, token: '' }
  const direction = mark && /^[-^_]/.test(token) ? token[0] : ''
  const replacement = value === '' ? stop : dynamic ? direction + '\\' + value
    : fingering ? (token.slice(0, -1) || '-') + value : articulationToken(value, direction, source.slice(end, end + 2))
  return source.slice(0, start) + separateCommand(source, start, end, replacement) + source.slice(end)
}

function moveMark(source, model, locations, event, change) {
  const { action, value, to } = change
  const { stream } = event.data
  const i = model.measures.findIndex(m => m.label === to?.bar)
  if (i < 0 || to.stream !== stream || !Number.isSafeInteger(to.index) || to.index < 0)
    invalid('Move the marking to a pitched note on the same staff.')
  const own = addressedMark(event, change)
  if (value !== undefined || !own) invalid('Choose a single existing marking.')
  const target = event.data.drums
    ? require('./drum-edit.cjs').drumEvents({ source, locations, measure: model.measures[i], stream,
      bar: i, dynamics, articulations })[to.index]
    : eventsInBar(source, locations, model.measures[i], stream, i, {})[to.index]
  const level = action === 'dynamic' && !event.data.drums
  if (!target || (!target.tokens.length && action !== 'text' && !level))
    unsupported('Move the marking to a pitched note on the same staff.')
  const focus = { stream, bar: to.bar, index: to.index, head: 0 }
  if (target.start === event.start) return { source, focus }
  if (target.post.some(m => m.kind === action && (action !== 'text' || m.text === own.text)))
    unsupported('The destination already has this kind of marking.')
  const { stop = '', closing } = level ? dynamicBoundary(model, event, true) : {}
  const { explicit } = level ? dynamicBoundary(model, target, false) : {}
  if (closing) {
    // Moving a closing level back onto its own opener would exchange
    // start and end levels, even with an explicit stop left behind.
    if (target.start < event.start &&
        target.post.some(m => m.kind === 'hairpin' && m.value !== '!'))
      unsupported('Moving this dynamic would change a hairpin.')
  }
  const original = marks(source, event, own)
  const { start, end } = explicit ? marks(source, target, explicit) : { start: target.end, end: target.end }
  const edited = patchRange(source, [
    { ...original, text: separateCommand(source, original.start, original.end, stop) },
    { start, end, text: separateCommand(source, start, end, original.token) },
  ])
  return { source: edited, focus }
}

function changeHead(source, event, change, focus, only, duration) {
  const text = headText(source, event, change, focus, only, duration)
  // A chord bracket can be the only separator after a compact command.
  return event.data.chord && /^[a-z]/.test(text) && /[a-zA-Z]/.test(source[event.start - 1] || '') ? ' ' + text : text
}

function headText(source, event, change, focus, only, duration) {
  const { data, item, tokens, start, headEnd } = event
  const { head } = focus
  const old = source.slice(start, headEnd)
  const { action } = change
  if (action === 'duration') return old === 'R' && duration !== data.duration ? 'r' : old
  if (action === 'rest' || (action === 'input' && change.pitch === 'r') || (action === 'delete' && tokens.length <= 1)) {
    if (event.grace) unsupported('Remove the grace group first.')
    if (data.postMarks.some(m => ornaments.has(m?.kind) || m?.kind === 'glissando'))
      unsupported('Remove the playing sign before replacing this note.')
    focus.head = 0
    if (!tokens.length && duration === data.duration) return old
    return only && duration === data.duration && data.bar !== '0' && !event.post.length && !event.trailingCommand ? 'R' : 'r'
  }
  if (action === 'delete') {
    if (tokens.length === 2 && data.postMarks.some(m => m?.kind === 'arpeggio'))
      unsupported('Remove the arpeggio before deleting this chord tone.')
    focus.head = Math.min(head, tokens.length - 2)
    if (tokens.length === 2) {
      const keep = tokens[1 - head]
      return keep.finger || keep.tie ? '<' + keep.text + '>' : keep.text
    }
    const left = head === 0 ? tokens[head].at : tokens[head - 1].at + tokens[head - 1].text.length
    const right = head === 0 ? tokens[1].at : tokens[head].at + tokens[head].text.length
    return source.slice(start, left) + separate(source, left, right, '') + source.slice(right, headEnd)
  }
  if (action === 'transpose' && !tokens.length) unsupported('Select a pitched note to transpose.')
  const pitch = checkPitch(action === 'transpose'
    ? transpose((item.notes?.[head] || item).pitch, change.semitones) : change.pitch)
  if (data.pitches.some((p, i) => p === pitch && (i !== head || action === 'add')))
    invalid('This pitch is already in the chord.')
  if (!tokens.length) return pitch
  if (action === 'add') {
    focus.head = tokens.length
    return item.type === 'chord' ? old.slice(0, -1) + ' ' + pitch + '>' : '<' + old + ' ' + pitch + '>'
  }
  // Leave forced/cautionary accidentals and inter-note spacing intact.
  const end = tokens[head].at + data.pitches[head].length
  return source.slice(start, tokens[head].at) + separate(source, tokens[head].at, end, pitch) + source.slice(end, headEnd)
}

function resize(source, event, events, duration) {
  if (duration === event.data.duration) return source.slice(event.durationAt)
  const { markings, tail } = rhythm.fit(source, event, events, duration, marks(source, event).end)
  return duration + markings + tail
}

// A step-input tie may fill the following rest, but never changes the
// pitches of an existing chord. Both endpoints commit in one undo step.
function tie(source, model, locations, i, events, focus, duration, partial = false) {
  const { stream, index } = focus
  const event = events[index]
  if (!event.tokens.length) invalid('Select a note to tie.')
  const mark = event.post.find(m => m.kind === 'tie')
  if (!mark && !event.tokens[focus.head]?.tied && event.post.some(m => m.name === 'laissezVibrer'))
    unsupported('Remove the laissez vibrer sign first.')
  if (mark && !partial) {
    const { start, end } = marks(source, event, mark)
    return { source: source.slice(0, start) + separateCommand(source, start, end, '') + source.slice(end), focus }
  }
  let j = index + 1
  if (j === events.length) {
    const next = model.measures[++i]
    events = next ? eventsInBar(source, locations, next, stream, i, {}) : []
    j = 0
  }
  const target = events[j]
  if (!target || target.start < event.end) unsupported('A tie needs a following note or rest.')
  if (target.data.alternating) unsupported('Remove the alternating tremolo first.')
  if (target.grace) unsupported('Remove the grace group first.')
  if ([...tieHeads(event).values(), ...tieHeads(target).values()].includes(null))
    unsupported('Each tie needs one matching pitch in the next note or chord.')
  if (partial) {
    const h = focus.head
    if (duration !== undefined && !target.tokens.length) {
      ticks(duration)
      const pitch = event.data.pitches[h]
      const continued = source.slice(0, target.start) + pitch + source.slice(target.headEnd, target.durationAt)
        + resize(source, target, events, duration)
      return { source: toggleHeadTie(continued, event, h, target, true),
        focus: { stream, bar: target.data.bar, index: j, head: 0 } }
    }
    const text = toggleHeadTie(source, event, h, target)
    const whole = !event.tokens[h].tied && event.tokens.every((t, n) => n === h || t.tied) &&
      completeChord(source, event, target)
    return { source: whole ? patchRange(source, whole) : text, focus }
  }
  if (event.tokens.some(t => t.tied)) unsupported('Remove the individual ties first.')
  const pitches = event.data.pitches
  if (target.data.pitches.length) {
    if (pitches.length !== target.data.pitches.length || pitches.some(p => !target.data.pitches.includes(p)))
      unsupported('Tie only matching pitches or continue into a rest.')
  } else {
    const value = duration ?? (target.data.durationTicks ? event.data.duration : target.data.duration)
    ticks(value)
    const head = pitches.length === 1 ? pitches[0] : '<' + pitches.join(' ') + '>'
    source = source.slice(0, target.start) + head + source.slice(target.headEnd, target.durationAt)
      + resize(source, target, events, value)
  }
  return {
    source: source.slice(0, event.end) + '~' + source.slice(event.end),
    focus: duration ? { stream, bar: target.data.bar, index: j, head: 0 } : focus,
  }
}

// A range always uses a single parser snapshot. Apply disjoint source changes
// in one pass so offsets remain valid even across staves and Unicode text.
function patchRange(source, patches) {
  const out = []
  let at = 0
  for (const { start, end, text } of patches.sort((a, b) => a.start - b.start)) {
    if (at > start || end < start || end > source.length) unsupported('Overlapping score edits.')
    out.push(source.slice(at, start), text)
    at = end
  }
  out.push(source.slice(at))
  return out.join('')
}

function priorSpan(model, { stream, bar, index }, kind) {
  // The native checker rejects broken slurs, but a second hairpin can silently
  // terminate the first one. Look behind the selection for an active span.
  const start = model.measures.findIndex(m => m.label === bar)
  for (let i = start; i >= 0; i--) {
    const raw = model.measures[i].bars[stream]?.items
    const items = raw && rhythm.flatten(musicForReading(raw), { tupletGraces: true })
    if (!items) unsupported('Check the preceding voices in score.ly.')
    const notes = items.map(row => row.item).filter(item => timed.has(item.type))
    if (i === start && index >= notes.length) invalid('Unknown range endpoint.')
    for (let j = (i === start ? index : notes.length) - 1; j >= 0; j--) {
      if (kind === 'tie') return !!(notes[j].post?.some(m => m.kind === 'tie') ||
        notes[j].notes?.some(n => n.post?.some(m => m.kind === 'tie')))
      if (kind === 'pedal' || kind === 'trillSpan') {
        const command = notes[j].post?.findLast(m => m.kind === 'command' && spanCommands.get(m.name)?.[0] === kind)
        if (command) return spanCommands.get(command.name)[1] === '('
        continue
      }
      const mark = notes[j].post?.findLast(m => m.kind === kind || (kind === 'hairpin' && m.kind === 'dynamic'))
      if (mark) return mark.kind === kind && ['(', '<', '>'].includes(mark.value)
    }
  }
  return false
}

function spanEdits(source, model, selected, operation, moving) {
  const slur = operation === 'slur' || operation === 'phraseSlur'
  const first = slur ? selected.findIndex(e => e.tokens.length) : 0
  const last = slur ? selected.findLastIndex(e => e.tokens.length) : selected.length - 1
  if (first < 0 || last <= first)
    invalid(slur ? 'Select at least two pitched events.' : 'Select at least two notes or rests.')
  const a = selected[first], b = selected[last]
  const kind = operation === 'phraseSlur' ? 'phrasing_slur' : slur ? 'slur' : 'hairpin'
  const opening = operation === 'phraseSlur' ? '\\(' : slur ? '(' : operation === 'crescendo' ? '\\<' : '\\>'
  const closing = operation === 'phraseSlur' ? '\\)' : slur ? ')' : '\\!'
  const overlap = () => unsupported('This span would overlap another marking.')
  function boundary(event, atEnd) {
    const pins = event.post.filter(m => m.kind === kind)
    if (slur) {
      if (pins.length > 1) overlap()
      return { own: pins[0] }
    }
    const levels = event.post.filter(m => m.kind === 'dynamic')
    const stop = pins.find(m => m.value === '!')
    const start = pins.find(m => ['<', '>'].includes(m.value))
    if (levels.length > 1 || (!atEnd && levels.length && stop) || pins.length + levels.length > 2 ||
        pins.length !== Number(!!start) + Number(!!stop) ||
        (start && event.post.indexOf(start) < event.post.indexOf(stop || levels[0]))) overlap()
    // At \!\> only one of the two tokens belongs to this range.
    return atEnd ? { own: stop, neighbor: start } : { own: start, neighbor: stop }
  }
  const { own: left, neighbor: previous } = boundary(a, false)
  const { own: right, neighbor: next } = boundary(b, true)
  const closesWithDynamic = !slur && b.data.dynamic !== ''
  const conflicts = e => e.post.some(m => m.kind === kind || (!slur && m.kind === 'dynamic'))
  if (moving && (!left || first !== 0 || last !== selected.length - 1))
    invalid('Select the existing span with its exact endpoints.')
  if (selected.slice(first + 1, last).some(conflicts) ||
      ((slur || !a.data.dynamic) && priorSpan(model, a.data, kind) !== !!previous)) overlap()
  const insert = (e, text) => {
    const { end } = marks(source, e)
    return { start: end, end, text: separateCommand(source, end, end, text) }
  }
  const erase = ({ start, end }) => ({ start, end, text: separateCommand(source, start, end, '') })
  function closeAt(event, neighbor) {
    if (!slur && event.data.dynamic) return []
    if (!neighbor) return [insert(event, closing)]
    // Rejoin a neighboring opener by putting the stop directly before it.
    const { start } = marks(source, event, neighbor)
    return [{ start, end: start, text: closing }]
  }
  // Append after any opening dynamic. A closing dynamic ends a hairpin on
  // its own. Toggling the span never removes either dynamic.
  if (!left && !right) return [insert(a, opening), ...closeAt(b, next)]
  if (!left || !(slur ? left.value === '(' : ['<', '>'].includes(left.value)) ||
      (right ? right.value !== closing.at(-1) : !closesWithDynamic)) overlap()
  const start = marks(source, a, left)
  if (moving) {
    const { events, fromStart } = moving
    const target = fromStart ? events[0] : events.at(-1)
    const old = fromStart ? a : b
    if (left.value !== opening.at(-1)) invalid('Select the existing span with its exact endpoints.')
    if (!slur && events.length < 2) invalid('Select at least two notes or rests.')
    if (!slur && events.some(e => e.data.alternating)) unsupported('Remove the alternating tremolo first.')
    if (slur && (events.length < 2 || !target.tokens.length)) invalid(fromStart
      ? 'Choose a pitched note before the end of the span.' : 'Choose a pitched note after the start of the span.')
    if (target.start === old.start) return []
    // At an old endpoint only the moved token disappears. A remaining
    // dynamic there would silently terminate a newly extended hairpin.
    const { own, neighbor } = boundary(target, !fromStart)
    const leaving = fromStart ? previous : next
    if (own || events.slice(1, -1).some(e => e.start === old.start
      ? leaving || (!slur && !!e.data.dynamic) : conflicts(e))) overlap()
    if (fromStart && events.length > selected.length && (slur || !target.data.dynamic) &&
        priorSpan(model, target.data, kind) !== !!neighbor) overlap()
    // The complete opening token includes a possible explicit slur direction.
    if (fromStart) return [erase(start), insert(target, start.token)]
    const patches = []
    if (right) patches.push(erase(marks(source, b, right)))
    patches.push(...closeAt(target, neighbor))
    return patches
  }
  if (left.value !== opening.at(-1)) return [{ ...start, text: start.token.slice(0, -1) + opening.at(-1) }]
  const remove = [erase(start)]
  if (right) remove.push(erase(marks(source, b, right)))
  return remove
}

// A pair of unmatched slur endpoints can otherwise be removed together,
// unintentionally joining two distinct slurs outside the selection.
function checkPhrase(selected, copy) {
  const open = new Set()
  let hairpin = false
  for (const e of selected) {
    if (e.data.alternating) unsupported('Remove the alternating tremolo first.')
    if (copy && e.trailingCommand && !['breathe', 'caesura'].includes(e.trailingCommand))
      unsupported('Copy passages with commands in score.ly.')
    for (const mark of e.post) {
      if (mark.kind === 'slur' || mark.kind === 'phrasing_slur') {
        if (open.has(mark.kind) === (mark.value === '(')) unsupported('Select the entire slur.')
        if (mark.value === '(') open.add(mark.kind)
        else open.delete(mark.kind)
      }
      if (mark.kind === 'command' && spanCommands.has(mark.name)) {
        const [kind, value] = spanCommands.get(mark.name)
        if (!copy && kind === 'pedal') continue
        if (open.has(kind) === (value === '(')) unsupported('Select the entire phrase including its end.')
        if (value === '(') open.add(kind)
        else open.delete(kind)
      }
      if (copy && mark.kind === 'hairpin') {
        if (!hairpin && mark.value === '!') unsupported('Select the entire hairpin.')
        hairpin = mark.value !== '!'
      }
      if (mark.kind === 'dynamic') hairpin = false
    }
  }
  if (open.size || hairpin || selected.at(-1).data.tied || selected.at(-1).tokens.some(t => t.tied) ||
      selected.at(-1).post.some(m => m.name === 'glissando'))
    unsupported('Select the entire phrase including its end.')
}

function copyEdits(source, model, groups, readBar, to) {
  const start = model.measures.findIndex(m => m.label === to?.bar)
  if (start < 0 || !model.streams.includes(to.stream) || !Number.isSafeInteger(to.index) || to.index < 0)
    invalid('Choose the first destination rest.')
  const originals = new Set(groups.flatMap(group => group.map(e => e.start)))
  if (['slur', 'phrasing_slur', 'hairpin', 'trillSpan', 'pedal'].some(kind => priorSpan(model, to, kind)))
    unsupported('Choose a destination outside existing spans.')
  return groups.map((group, offset) => {
    const rests = readBar(start + offset, to.stream)
    const index = offset ? 0 : to.index
    const first = rests[index]
    if (!first || first.onset !== group[0].onset) unsupported('Choose a rest on the same beat.')
    if (group.some(e => e.data.beam)) {
      // Check both boundaries with the same rules as automatic beaming.
      const bar = model.measures.findIndex(m => m.label === group[0].data.bar)
      editBeams({ source, events: readBar(bar, group[0].data.stream), selected: group,
        marks, change: { operation: 'unbeam' } })
    }
    const music = rhythm.copyMusic(source, group, marks)
    const finish = group.at(-1).finish
    if (!Number.isSafeInteger(finish)) unsupported('Choose a complete rhythmic group.')
    let until = first.onset, end = first.start
    for (let j = index; until < finish; j++) {
      const rest = rests[j]
      if (!rest || rest.data.tuplet || rest.tokens.length || rest.post.length || rest.trailingCommand || originals.has(rest.start)
          || !/^[ \t]*$/.test(source.slice(end, rest.start)))
        unsupported('Copy needs enough consecutive unmarked rests.')
      until += rhythm.eventTicks(rest.data)
      end = rest.end
    }
    if ((offset < groups.length - 1 || group[0].item.type === 'mrest') &&
        (until !== finish || end !== rests.at(-1).end))
      unsupported('The bar lengths do not match.')
    return { start: first.start, end, text: music + padding(finish, until - finish) }
  })
}

function rangeEdit(source, model, locations, i, change, focus, staffModel, staffLocations) {
  const { stream, end, operation, semitones, to, moveStart, moveEnd } = change
  const playing = ['pedal', 'trillSpan'].includes(operation)
  const span = playing || ['slur', 'phraseSlur', 'crescendo', 'decrescendo'].includes(operation)
  if (!span && (moveStart !== undefined || moveEnd !== undefined)) invalid('Only spans have a movable endpoint.')
  if (moveStart !== undefined && moveEnd !== undefined) invalid('Move only one endpoint at a time.')
  function readBar(n, voice) {
    const measure = model.measures[n]
    const events = measure && eventsInBar(source, locations, measure, voice, n, {}, span, span)
    if (events?.length && events.every(Boolean)) return events
    // Span edits only patch their endpoints. Check the actual interval in
    // through(), including every bar of a proposed endpoint move.
    const items = measure?.bars[voice]?.items
    if (span && events?.length && plainSpacerGaps(events, items)) return events
    // Permit a partial voice's plain spacers outside these local edits.
    if (!events?.length || n !== i || end.bar !== focus.bar || voice !== stream ||
        !['transpose', 'interval', 'articulation'].includes(operation) ||
        staffModel.measures[n].bars[voice]?.items[0]?.type !== 'sim' || items.length !== events.length ||
        events.some((event, j) => event ? event.item !== items[j] :
          (j >= focus.index && j <= end.index) || items[j].type !== 'skip' || items[j].post?.length))
      unsupported('Select a continuous passage of simple notes and rests.')
    return events
  }
  function through(stop, from = focus) {
    const first = from === focus ? i : model.measures.findIndex(m => m.label === from?.bar)
    const last = model.measures.findIndex(m => m.label === stop?.bar)
    if (first < 0 || last < first || (from.stream !== undefined && from.stream !== stream) ||
        (stop.stream !== undefined && stop.stream !== stream) ||
        !Number.isSafeInteger(from.index) || from.index < 0 ||
        !Number.isSafeInteger(stop.index) || stop.index < 0 || (last === first && stop.index < from.index))
      invalid('Select a forward range on one staff.')
    const groups = []
    for (let n = first; n <= last; n++) {
      const events = readBar(n, stream)
      if ((n === first && !events[from.index]) || (n === last && !events[stop.index])) invalid('Unknown range endpoint.')
      const segment = events.slice(n === first ? from.index : 0, n === last ? stop.index + 1 : events.length)
      if (segment.some(e => !e)) unsupported('Select a continuous passage of simple notes and rests.')
      groups.push(segment)
    }
    return groups
  }
  const groups = through(end)
  const selected = groups.flat()
  if (selected.some(e => e.data.alternating) &&
      !['transpose', 'interval', 'respell', 'articulation', 'regroupRests'].includes(operation))
    unsupported('Remove the alternating tremolo first.')
  let patches = []
  if (operation === 'regroupRests') {
    const { editRestGroups } = require('./regroup-rests.cjs')
    return editRestGroups({ source, model, staffModel, locations, staffLocations, i, groups, selected, change, focus,
      readBar, eventsInBar, marks, patchRange })
  }
  if (operation === 'respell') {
    const { editSpelling } = require('./respell.cjs')
    return editSpelling({ source, model, staffModel, locations, i, groups, selected, change, focus,
      readBar, eventsInBar, marks, patchRange, priorSpan, checkPitch, contexts, sharpNames, flatNames, octaveMarks })
  }
  if (operation === 'regroup') {
    const { regroupTuplet } = require('./regroup-tuplet.cjs')
    return regroupTuplet({ source, model, staffModel, events: readBar(i, stream), selected, change, focus, marks,
      priorSpan, checkPhrase, separateCommand })
  }
  if (operation === 'place' || operation === 'move' || operation === 'exchange') {
    const { editPassage } = require('./passage-paste.cjs')
    return editPassage({ source, model, staffModel, staffLocations, locations, i, groups, selected, change, focus, readBar, eventsInBar,
      marks, patchRange, checkPhrase, priorSpan, separateCommand })
  }
  if (['transpose', 'interval', 'clear'].includes(operation) &&
      (selected.at(-1).data.tied || selected.at(-1).tokens.some(t => t.tied) ||
        priorSpan(model, focus, 'tie'))) unsupported('Select the entire tie.')
  if (operation === 'interval') {
    const { intervalEdits } = require('./interval.cjs')
    patches = intervalEdits({ source, model, selected, change, contexts, checkPitch, marks })
  } else if (operation === 'transpose') {
    if (![1, -1, 12, -12].includes(semitones)) invalid('Move the passage by a semitone or octave.')
    for (const e of selected) {
      const pitches = new Set()
      for (const [j, { at, pitch }] of (e.grace?.tokens || []).entries()) {
        const text = checkPitch(transpose(pitch, semitones))
        patches.push({ start: at, end: at + e.grace.notes[j].pitch.length, text })
      }
      for (const [h, { at }] of e.tokens.entries()) {
        const text = checkPitch(transpose((e.item.notes?.[h] || e.item).pitch, semitones))
        if (pitches.has(text)) invalid('This pitch is already in the chord.')
        pitches.add(text)
        const prev = e.tokens[h - 1]
        const gap = prev && at === prev.at + prev.text.length ? ' ' : ''
        patches.push({ start: at, end: at + e.data.pitches[h].length, text: gap + text })
      }
    }
    if (!patches.length) invalid('Select a pitched note to transpose.')
  } else if (operation === 'clear') {
    focus.head = 0
    checkPhrase(selected, false)
    for (const [offset, group] of groups.entries()) {
      patches.push(...editBeams({ source, events: readBar(i + offset, stream), selected: group,
        marks, change: { operation: 'unbeam' } }))
    }
    for (const e of selected) {
      if (e.grace) patches.push({ start: e.grace.start, end: e.start,
        text: /[a-z]/i.test(source[e.grace.start - 1] || '') ? ' ' : '' })
      if (e.tokens.length) patches.push({ start: e.start, end: e.headEnd, text: 'r' })
      if (e.data.tremolo) patches.push({ start: e.durationAt + e.data.duration.length, end: e.end, text: '' })
      for (const m of e.post) {
        if (m.kind === 'slur' || m.kind === 'phrasing_slur' ||
            (m.kind === 'command' && ['arpeggio', 'laissezVibrer', 'glissando', 'startTrillSpan', 'stopTrillSpan'].includes(m.name)) ||
            (e.tokens.length && ['tie', 'fingering', 'articulation'].includes(m.kind)))
          patches.push({ ...marks(source, e, m), text: '' })
      }
    }
  } else if (operation === 'articulation') {
    patches = toggleArticulations({ source, selected, value: change.value, marks, separateCommand })
  } else if (['beam', 'unbeam', 'noBeam'].includes(operation)) {
    patches = editBeams({ source, events: readBar(i, stream), selected, change, marks })
  } else if (span) {
    let moving
    if (moveStart !== undefined) moving = { fromStart: true, events: through(end, moveStart).flat() }
    if (moveEnd !== undefined) moving = { fromStart: false, events: through(moveEnd).flat() }
    patches = playing
      ? playingSpanEdits({ source, model, staffModel, selected, operation, moving, marks, separateCommand })
      : spanEdits(source, model, selected, operation, moving)
    if (moveStart !== undefined) focus = { stream, bar: moveStart.bar, index: moveStart.index, head: 0 }
  } else if (operation === 'copy') {
    checkPhrase(selected, true)
    patches = copyEdits(source, model, groups, readBar, to)
    focus = { stream: to.stream, bar: to.bar, index: to.index, head: 0 }
  } else invalid('Unknown range operation.')
  return { source: patchRange(source, patches), focus }
}

// An added onset before a verse, or a melisma inside it, can shift every later
// syllable in a valid score. Recheck sung positions for operations that can.
async function guardMusic(snapshot, change, result, signal) {
  if (result.source === snapshot.source) return result
  let after
  // Repeat boundaries also apply to subsequent note edits. A tie across a
  // jump can pass syntax checks while pointing to the wrong sounding note.
  if (snapshot.model.tail.some(row => row.value?.items?.some(item => item.type === 'repeat'))) {
    after = await parse(result.source, signal)
    checkRepeatMusic({ source: result.source, ...after })
  }
  const { action, operation } = change
  const changesSinging = ['input', 'rest', 'add', 'delete', 'tie', 'headTie', 'commonTies', 'tiedDuration', 'addVoice'].includes(action) ||
    (action === 'range' && ['slur', 'copy', 'clear'].includes(operation))
  if (!changesSinging || !snapshot.model.tail.some(row => row.value?.type === 'lyrics')) return result
  const target = action === 'range' && operation === 'copy' ? change.to.stream : change.stream
  const original = lyricMap(snapshot)
  const voice = original.get(target)
  if (!voice) unsupported('Edit these lyrics in score.ly.')
  if (!voice.verses.length) return result
  after ??= await parse(result.source, signal)
  const notes = sungNotes(after.model, target)
  if (!notes || notes.length < voice.slots.length) unsupported('This change would shift the lyrics.')
  // Cutting an incoming tie can replace one sung onset with another while
  // keeping the same slot count. Check addresses through the last syllable.
  if (notes.length !== voice.slots.length || operation === 'slur' ||
      ['delete', 'rest', 'add', 'commonTies', 'tiedDuration'].includes(action)) {
    const last = Math.max(...voice.verses.map(v => v.items.findLastIndex(item => item.value)))
    for (let i = 0; i <= last; i++) {
      const { bar, index } = voice.slots[i]
      if (notes[i].bar !== bar || notes[i].index !== index) unsupported('This change would shift the lyrics.')
    }
  }
  return result
}

async function editScore(source, change, { signal } = {}) {
  const { stream, bar, index, head = 0, action } = change || {}
  if (change?.scope !== undefined && (!['local', 'chain'].includes(change.scope) ||
      !['add', 'delete', 'rest'].includes(action))) invalid('Choose this position or the whole tie.')
  if (action === 'input' && change.pitches !== undefined) {
    const { editChordInput } = require('./chord-input.cjs')
    return editChordInput({ source, change, signal, editScore, checkPitch, parse, eventsInBar })
  }
  if (action === 'copyDynamics') {
    const { copyDynamics } = require('./dynamic-copy.cjs')
    return copyDynamics(source, change, signal)
  }
  if (action === 'moveHairpinTransition') {
    const { moveHairpinTransition } = require('./hairpin-transition.cjs')
    return moveHairpinTransition(source, change, signal)
  }
  if (action === 'staffMarks') {
    const { editStaffMarks } = require('./staff-marks.cjs')
    const { model, locations } = await parse(source, signal)
    const result = editStaffMarks({ source, model, locations, change, eventsInBar, marks,
      patchRange, separateCommand, dynamics, signal })
    return guardMusic({ source, model, locations }, change, result, signal)
  }
  if (action === 'transposeBars') {
    const { transposeBars } = require('./transpose-bars.cjs')
    const snapshot = { source, ...await parse(source, signal) }
    const result = await transposeBars({ ...snapshot, eventsInBar, marks, checkPitch, contexts, parse, patchRange }, change, signal)
    return guardMusic(snapshot, change, result, signal)
  }
  if (action === 'staffRange') {
    const { editStaffRange } = require('./staff-range.cjs')
    const { model, locations } = await parse(source, signal)
    const result = await editStaffRange({ source, model, locations, change, signal })
    return guardMusic({ source, model, locations }, change, result, signal)
  }
  if (action === 'batchPitches' || action === 'batchArticulation') {
    const { editBatchPitches, editBatchArticulation } = require('./batch-pitches.cjs')
    const { model, locations } = await parse(source, signal)
    const context = { source, model, locations, change, eventsInBar, patchRange }
    const result = action === 'batchArticulation'
      ? editBatchArticulation({ ...context, marks, separateCommand })
      : editBatchPitches({ ...context, transpose, checkPitch, sharpNames, flatNames, octaveMarks })
    return guardMusic({ source, model, locations }, change, result, signal)
  }
  if (action === 'batchRestVisibility') {
    const { editBatchRestVisibility } = require('./rest-visibility.cjs')
    const { model, locations } = await parse(source, signal)
    return editBatchRestVisibility({ source, model, locations, change, eventsInBar })
  }
  if (action === 'batchMarks') {
    const { editBatchMarks } = require('./batch-marks.cjs')
    const { model, locations } = await parse(source, signal)
    const result = editBatchMarks({ source, model, locations, change, eventsInBar, marks,
      patchRange, separateCommand, dynamics, fingerings })
    return guardMusic({ source, model, locations }, change, result, signal)
  }
  if (typeof stream !== 'string' || typeof bar !== 'string' || !Number.isSafeInteger(index) || index < 0 ||
      !Number.isSafeInteger(head) || head < 0) invalid('Choose an event in the current score.')
  if (!['pitch', 'transpose', 'add', 'delete', 'rest', 'input', 'duration', 'dynamic', 'articulation', 'fingering',
    'tie', 'headTie', 'commonTies', 'tiedDuration', 'headFingering', 'accidental', 'range', 'tuplet', 'untuplet', 'addVoice', 'removeVoice', 'text', 'harmony',
    'clef', 'tempo', 'keyChange', 'meterChange', 'rehearsal', 'barline', 'repeat', 'pickup', 'moveToVoice', 'swapVoices',
    'glissando', 'breath', 'grace', 'lyrics', 'drum', 'restVisibility', 'alternating', 'splitBar', 'joinBars', ...ornaments].includes(action))
    invalid('Unknown editing action.')
  const { model, locations } = await parse(source, signal)
  const i = model.measures.findIndex(m => m.label === bar)
  if (i < 0 || !model.streams.includes(stream)) invalid('Unknown staff or bar.')
  if (action === 'drum' || (model.measures[i].bars[stream]?.mode === 'drum' &&
      ['articulation', 'dynamic'].includes(action))) {
    const { editDrum } = require('./drum-edit.cjs')
    const result = editDrum({ source, model, locations, i, change, focus: { stream, bar, index, head },
      dynamics, articulations, changeMark, moveMark, marks, separateCommand })
    return guardMusic({ source, model, locations }, change, result, signal)
  }
  if (action === 'grace' && model.measures[i].bars[stream].items?.[0]?.type === 'sim') {
    const result = editVoiceGrace({ source, model, locations, i, change, eventsInBar })
    return guardMusic({ source, model, locations }, change, result, signal)
  }
  if (action === 'restVisibility') {
    const { editRestVisibility } = require('./rest-visibility.cjs')
    return editRestVisibility({ source, model, locations, change, eventsInBar })
  }
  if (action === 'splitBar' || action === 'joinBars') {
    const { editDivideBar } = require('./divide-bar.cjs')
    return editDivideBar({ source, model, locations, change, eventsInBar, marks, patchRange, signal })
  }
  if (action === 'lyrics') return editLyrics({ source, model, locations, change })
  if (action === 'moveToVoice' || action === 'swapVoices') {
    const { editVoiceTransfer } = require('./voice-transfer.cjs')
    const result = await editVoiceTransfer({ source, model, locations, i, change, eventsInBar, marks, signal,
      patchRange, checkPhrase, priorSpan, separateCommand })
    return guardMusic({ source, model, locations }, change, result, signal)
  }
  if (action === 'addVoice' || action === 'removeVoice') {
    const result = editVoices(source, model, locations, i, change)
    if (action === 'addVoice' && change.end !== undefined) await checkVoicePlayback(source, result.source, signal)
    return guardMusic({ source, model, locations }, change, result, signal)
  }
  if (action === 'rehearsal') return editRehearsal({ source, model, locations, change })
  if (action === 'barline') return editBarline({ source, model, locations, change })
  if (action === 'repeat') return editRepeat({ source, model, locations, change })
  if (action === 'pickup') return editPickup({ source, model, locations, change })
  if (action === 'tempo') return editTempo({ source, model, locations, change, signal })
  if (action === 'keyChange') return editKeyChange({ source, model, locations, change })
  if (action === 'meterChange') {
    if (![undefined, false, true].includes(change.rebar)) invalid('Choose a supported time signature.')
    if (change.rebar) return rebarScore({ source, model, locations, change, eventsInBar, marks, priorSpan, signal })
    return editMeterChange({ source, model, locations, change })
  }
  if (action === 'grace' && model.measures[i].bars[stream]?.items?.some(item => item.type === 'sim'))
    unsupported('Edit this grace group in score.ly.')
  if (action === 'clef' && model.measures[i].bars[stream]?.items?.some(item => item.type === 'sim'))
    unsupported('Edit this clef in score.ly.')
  if (action === 'dynamic' || (action === 'range' && ['crescendo', 'decrescendo'].includes(change.operation)))
    require('./dynamic-voices.cjs').guardStaffDynamics(model, change)
  const view = projectVoice(model, locations, change, { source, eventsInBar })
  const result = editEvent(source, view.model, view.locations, i, view.change, model, locations)
  if (view.extended?.size && result.source !== source && ['pitch', 'transpose', 'accidental'].includes(action)) {
    const after = await parse(result.source, signal)
    guardVoicePitches({ source: result.source, ...after, eventsInBar }, view.extended, stream)
  }
  if (view.restore) {
    result.focus = view.restore(result.focus)
    if (result.selectionEnd) result.selectionEnd = view.restore(result.selectionEnd)
    if (result.clipboard) result.clipboard = { ...view.restore(result.clipboard), end: view.restore(result.clipboard.end) }
  }
  return guardMusic({ source, model, locations }, change, result, signal)
}

function editEvent(source, model, locations, i, change, staffModel, staffLocations) {
  const { stream, bar, index, head = 0, action } = change
  // Local notes and line endpoints keep an inline tempo at the same beat.
  // Never move a tempo with a rhythmic rewrite or a pasted phrase.
  const atOnset = localEdit(change)
  const local = ['pitch', 'transpose', 'accidental', 'duration', 'add', 'delete', 'rest', 'tie', 'headTie',
    'headFingering', 'dynamic', 'articulation', 'fingering', 'text', 'harmony'].includes(action) ||
    (action === 'input' && change.mode !== 'insert')
  const events = eventsInBar(source, locations, model.measures[i], stream, i, {}, local || atOnset, action === 'grace' || atOnset)
  const event = events[index]
  if (!event) unsupported('This event cannot be edited directly. Edit it in score.ly.')
  if (head >= Math.max(1, event.tokens.length)) invalid('Unknown note in this chord.')
  const focus = { stream, bar, index, head }
  if (action === 'alternating') {
    const { editAlternating } = require('./alternating.cjs')
    return editAlternating({ source, model, staffModel, locations, i, event, events, change, focus,
      eventsInBar, marks, patchRange, separateCommand, priorSpan })
  }
  if (event.data.alternating && !['pitch', 'transpose', 'accidental', 'add', 'range', 'dynamic', 'articulation',
    'headFingering', 'fingering', 'text', 'harmony'].includes(action) &&
      !(action === 'delete' && event.tokens.length > 1)) unsupported('Remove the alternating tremolo first.')
  if (action === 'input' && change.mode !== undefined) {
    if (!['replace', 'insert'].includes(change.mode)) invalid('Choose whether to replace or insert notes.')
    if (change.acrossBars !== undefined && typeof change.acrossBars !== 'boolean') invalid('Choose whether to tie across bars.')
    if (change.mode === 'insert') {
      const { insertInput } = require('./insert-input.cjs')
      return insertInput({ source, model, staffModel, locations, staffLocations, i, events, change, focus,
        checkPitch, eventsInBar, marks, patchRange, separateCommand, priorSpan, checkPhrase })
    }
  }
  if (change.acrossBars !== undefined) {
    if (action !== 'input' || typeof change.acrossBars !== 'boolean') invalid('Choose whether to tie across bars.')
    if (change.acrossBars) {
      const extended = carryInput({ source, model, staffModel, locations, i, events, change, focus, checkPitch, eventsInBar, patchRange })
      if (extended) return extended
    }
  }
  if (action === 'input' && change.offset !== undefined)
    return editRestInput({ source, event, events, change, focus, checkPitch })
  if (action === 'grace') return editGrace({ source, model, locations, i, event, events, change, focus, eventsInBar })
  if (event.grace && (action === 'tuplet' || (action === 'clef' && index !== 0)))
    unsupported('Edit this grace group in score.ly.')
  if (action === 'clef') return editClef({ source, model, locations, i, event, change, focus })
  if (ornaments.has(action)) return editOrnament({ source, event, change, focus, marks, separateCommand })
  if (action === 'glissando' || action === 'breath') return editPhrasing({
    source, model, locations, i, event, events, change, focus, marks, separateCommand, eventsInBar,
  })
  const repitch = pitch => tieChain({ source, model, locations, i, stream, index, head,
    eventsInBar, events, pitch, patchRange })
  if ((action === 'pitch' || action === 'transpose') && event.tokens.length) {
    const pitch = checkPitch(action === 'pitch' ? change.pitch :
      transpose((event.item.notes?.[head] || event.item).pitch, change.semitones))
    const chain = repitch(pitch)
    if (chain) return chain
  }
  if (action === 'accidental') {
    const token = event.tokens[head]
    if (!token) invalid('Choose a pitched note for the accidental.')
    const pitch = event.data.pitches[head]
    const { key } = contexts(model).get(stream + '.' + bar) || {}
    const next = accidental({ pitch, suffix: token.suffix, key }, change)
    checkPitch(next.pitch)
    if (pitch !== next.pitch) {
      const chain = repitch(next.pitch)
      if (chain) return chain
    }
    if (event.data.pitches.some((p, n) => n !== head && p === next.pitch))
      invalid('This pitch is already in the chord.')
    const end = token.at + pitch.length + token.suffix.length
    const spelling = separate(source, token.at, end, next.pitch + next.suffix)
    return { source: source.slice(0, token.at) + spelling + source.slice(end), focus }
  }
  if (action === 'tiedDuration')
    return editTiedDuration({ source, model, staffModel, locations, i, events, change, focus, eventsInBar, marks, patchRange })
  if (action === 'commonTies' || (action === 'headTie' && event.data.chord && event.data.tied))
    return editCommonTies({ source, model, staffModel, locations, i, events, change, focus, eventsInBar, patchRange, marks, separateCommand })
  if (action === 'headTie') return tie(source, model, locations, i, events, focus, change.duration, true)
  const headMark = action === 'fingering' && Number.isSafeInteger(change.markIndex)
    ? event.data.postMarks[change.markIndex]?.head : undefined
  if ((['articulation', 'fingering', 'dynamic'].includes(action) &&
      (change.direction !== undefined || change.swap !== undefined)) ||
      (action === 'fingering' && change.to !== undefined && (headMark != null || change.to?.head != null))) {
    const { editMarkPlacement } = require('./mark-placement.cjs')
    return editMarkPlacement({ source, model, staffModel, locations, i, event, events, change, focus,
      eventsInBar, marks, patchRange, separateCommand })
  }
  if (action === 'headFingering' || headMark != null) {
    if (change.to !== undefined) unsupported('Select a chord tone for this fingering.')
    focus.head = headMark ?? head
    return { source: setHeadFingering(source, event, focus.head, change.value), focus }
  }
  if (action === 'tuplet') return rhythm.makeTuplet(source, event, events, change, focus, marks)
  if (action === 'untuplet') return rhythm.dissolveTuplet(source, event, events, focus, marks)
  if (action === 'range') return rangeEdit(source, model, locations, i, change, focus, staffModel, staffLocations)
  if (action === 'tie') return tie(source, model, locations, i, events, focus, change.duration)
  if (action === 'harmony') return editHarmony({ source, event, change, marks, focus, separateCommand, events, i, priorSpan,
    eventsInBar, model, staffModel, locations, patchRange })
  if (action === 'text') {
    if (change.to === undefined) return editText({ source, event, change, marks, focus, separateCommand })
    if (!Number.isSafeInteger(change.markIndex) || change.direction !== undefined)
      invalid('Choose a single printed text instruction.')
    return moveMark(source, model, locations, event, change)
  }
  if (action === 'dynamic' || action === 'articulation' || action === 'fingering') {
    if (change.to !== undefined) return moveMark(source, model, locations, event, change)
    return { source: changeMark(source, event, change, model), focus }
  }

  if (event.data.durationTicks && !event.data.alternating && ['delete', 'rest'].includes(action)) return { source, focus }
  if (['add', 'delete', 'rest'].includes(action)) {
    const changed = editTiedChord({ source, model, staffModel, locations, i, events, change, focus,
      eventsInBar, marks, separateCommand, patchRange, changeHead })
    if (changed) return changed
  }
  const duration = action === 'input' || action === 'duration' ? change.duration
    : event.data.durationTicks && !event.data.alternating ? '4' : event.data.duration
  ticks(duration)
  const text = changeHead(source, event, change, focus, events.length === 1, duration)
  const result = source.slice(0, event.start) + text + source.slice(event.headEnd, event.durationAt)
    + resize(source, event, events, duration)
  return { source: result, focus }
}

module.exports = { listEvents, editScore, parse, contexts, eventsInBar, marks, patchRange, checkPitch, guardMusic }
