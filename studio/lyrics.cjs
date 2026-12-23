'use strict'

const { EngineError } = require('./engine-process.cjs')
const { linearAssemblies, focusAt } = require('./assembly.cjs')
const { flatten, timed } = require('./rhythm.cjs')
const { parseVerse, validSyllable, writtenVerse } = require('./renderer/lyric-entry.js')

const invalid = message => { throw new EngineError('invalid_edit', message) }
const unsupported = () => { throw new EngineError('unsupported_edit', 'Edit these lyrics in score.ly.') }
const verify = condition => { if (!condition) unsupported() }
const badText = () => invalid('Enter a valid verse with up to 16384 characters.')
const names = ['One', 'Two', 'Three', 'Four', 'Five', 'Six', 'Seven', 'Eight']

// \lyricsto advances once per sung onset. Unlike a phrasing slur, a normal
// slur covers its following notes. Neither a grace nor a tied continuation
// takes a syllable. Logical indices still include rests and spacers.
function sungNotes(model, stream) {
  const slots = []
  let tied = false, slurred = false
  for (const measure of model.measures) {
    const bar = measure.bars[stream]
    const rows = flatten(bar?.items)
    if (!rows || bar.mode === 'drum') return
    let index = 0
    for (const { item } of rows) {
      if (!timed.has(item.type)) continue
      if (item.type === 'note' || item.type === 'chord') {
        if (!slurred && !tied) slots.push({ bar: measure.label, index })
        if (slots.length > 4096) return
        tied = item.post?.some(m => m.kind === 'tie') || item.notes?.some(n => n.post?.some(m => m.kind === 'tie'))
      } else if (tied) return
      for (const mark of item.post || []) {
        if (mark.kind !== 'slur') continue
        if ((mark.value === '(') === slurred) return
        slurred = mark.value === '('
      }
      index++
    }
  }
  if (!tied && !slurred && slots.length) return slots
}

// Only music has native offsets. Match definitions after the last located event,
// in parser order, on a mask that hides comments, quoted lyrics and labels.
function declarations(mask, model, locations) {
  const defs = new Map(), streams = new Map()
  const header = /(?<![A-Za-z0-9_\\])([A-Za-z]+)\s*=\s*(\\lyricmode\s*)?\{/g
  let first = -1
  for (const { at } of locations.values()) header.lastIndex = Math.max(header.lastIndex, at)
  for (const node of model.tail) {
    if (node.type !== 'assign') continue
    const { name, value } = node
    const head = header.exec(mask)
    verify(head?.[1] === name && !defs.has(name) && !streams.has(name))
    if (value.type === 'lyrics') {
      const body = header.lastIndex, close = mask.indexOf('}', body)
      verify(first < 0 && head[2] && close >= body && !mask.slice(body, close).includes('{'))
      defs.set(name, { name, rows: value.items, start: head.index, body, close, end: close + 1 })
      header.lastIndex = close + 1
    } else {
      verify(value.type === 'seq' && !head[2])
      if (first < 0) first = head.index
      streams.set(name, value.items.find(item => item.type === 'bar_ref')?.stream)
    }
  }
  const scoreHead = /\\score\b/g
  scoreHead.lastIndex = header.lastIndex
  const score = scoreHead.exec(mask)?.index
  verify(first >= 0 && score > first)
  return { defs, streams, first, score }
}

// The first component of l:N:M is the Lyrics context order, not the
// variable declaration order. M counts printed syllables, excluding _.
function readVerse(source, mask, def, order, count, verse, sourceSpans) {
  const items = [], spans = []
  let pos = def.body, printed = 0, stanza = false
  function take(token) {
    while (pos < def.close && /\s/.test(mask[pos])) pos++
    const start = pos
    verify(source.startsWith(token, start))
    pos += token.length
    verify(pos <= def.close && (pos === def.close || /\s/.test(mask[pos])))
    return start
  }
  for (const row of def.rows) {
    if (row.type === 'comment') continue
    if (row.lily) {
      verify(!items.length && !stanza && /^\\set stanza = "(?:[^"\\\r\n]|\\["\\])+"$/.test(row.lily))
      take(row.lily)
      stanza = true
      continue
    }
    verify(items.length < count && !(row.hyphen && row.extender))
    const token = row.skip ? '_' : row.text
    verify(typeof token === 'string' && token.length)
    const start = take(token), wordEnd = pos
    const item = { value: '' }
    if (!row.skip) {
      let word = token
      if (token.startsWith('"')) {
        verify(/^"(?:[^"\\\r\n]|\\["\\])*"$/.test(token))
        word = token.slice(1, -1).replace(/\\(["\\])/g, '$1')
      }
      verify(word && validSyllable(word))
      item.value = word
      item.anchor = 'l:' + order + ':' + printed++
      // Keep UTF-16 offsets in the original file. The editor highlights
      // the literal word (quotes included) independently of a connector.
      if (sourceSpans) item.sourceSpan = { start, end: wordEnd }
      if (row.hyphen || row.extender) {
        const sign = take(row.hyphen ? '--' : '__')
        verify(!source.slice(wordEnd, sign).includes('%'))
        item[row.hyphen ? 'hyphen' : 'extender'] = true
        if (sourceSpans) item[row.hyphen ? 'hyphenSpan' : 'extenderSpan'] = { start: sign, end: pos }
      }
    }
    items.push(item)
    spans.push({ start, wordEnd, end: pos })
  }
  verify(!mask.slice(pos, def.close).trim())
  while (items.length < count) items.push({ value: '' })
  let text
  try { text = writtenVerse(items) } catch { unsupported() }
  return { data: { verse, name: def.name, text, items }, spans }
}

// Walk the context tree in print order over its source tokens. A verse belongs
// only to a named Voice in the preceding staff of the same group.
function locate(context, sourceSpans = false) {
  const { source, model, locations, assemblies = linearAssemblies(context) } = context
  const scoreNode = model.tail.findLast(node => node.type !== 'comment')
  verify(assemblies && scoreNode?.type === 'score')
  const music = scoreNode.items.find(node => node.type !== 'comment')
  const multiple = music?.type === 'sim'
  const nodes = (multiple ? music.items : [music]).filter(n => n?.type !== 'comment')
  const mask = source.replace(/%[^\r\n]*|"(?:\\[^\r\n]|[^"\\\r\n])*"/g, token =>
    token[0] === '%' ? ' '.repeat(token.length) : '"' + ' '.repeat(token.length - 2) + '"')
  const { defs, streams, first, score } = declarations(mask, model, locations)
  const staves = new Map(), voices = new Set(), used = new Set()
  let pos = score, staff, order = 0
  function take(pattern) {
    while (pos < mask.length && /\s/.test(mask[pos])) pos++
    pattern.lastIndex = pos
    const token = pattern.exec(mask)
    verify(token)
    pos = pattern.lastIndex
    return token
  }
  function* rows(children, grouped) {
    for (const node of children) {
      if (node.type === 'comment') continue
      verify(node.keyword === 'new')
      if (node.context === 'StaffGroup' || node.context === 'PianoStaff') {
        verify(node.music?.type === 'sim')
        const group = take(/\\new\s+(StaffGroup|PianoStaff)\b/y)
        verify(group[1] === node.context)
        if (node.name) take(/=\s*" *"/y)
        if (node.with) take(/\\with\s*\{[^{}]*\}/y)
        take(/<</y)
        yield* rows(node.music.items, true)
        take(/>>/y)
        staff = undefined
      } else {
        verify(['Staff', 'DrumStaff', 'Lyrics'].includes(node.context))
        yield { node, parent: children, grouped }
      }
    }
  }
  take(/\\score\s*\{/y)
  if (multiple) take(/<</y)
  for (const { node, parent, grouped } of rows(nodes, multiple)) {
    if (node.context === 'Lyrics') {
      const { voice, music: ref } = node.music
      const def = defs.get(ref?.name)
      verify(staff?.parent === parent && staff.slots && staff.voice && staff.voice === voice && node.music.type === 'lyricsto' &&
        ref?.type === 'ref' && def && !used.has(def.name) && staff.verses.length < names.length)
      const start = take(/\\new\s+Lyrics\s+\\lyricsto\s*/y).index
      const label = take(/" *"/y)
      verify(source.slice(label.index + 1, pos - 1) === voice && take(/\\([A-Za-z]+)/y)[1] === def.name)
      used.add(def.name)
      const verse = readVerse(source, mask, def, order++, staff.slots.length, staff.verses.length + 1, sourceSpans)
      staff.verses.push({ ...verse, def, start, end: pos })
      continue
    }
    const header = take(/\\new\s+(Staff|DrumStaff)\b/y)
    verify(header[1] === node.context)
    const start = header.index
    if (node.name) take(/=\s*" *"/y)
    if (node.with) take(/\\with\s*\{[^{}]*\}/y)
    let ref = node.music, voice
    const sim = ref.type === 'sim'
    if (sim) {
      verify(ref.items.length === 1)
      take(/<</y)
      ref = ref.items[0]
    }
    if (ref.type === 'context') {
      voice = ref.name
      verify(ref.context === 'Voice' && ref.keyword === 'new' && voice && !voices.has(voice))
      take(/\\new\s+Voice\s*=\s*/y)
      const name = take(/" *"/y)
      verify(/^[a-zA-Z][a-zA-Z0-9_]*$/.test(voice) && source.slice(name.index + 1, pos - 1) === voice)
      voices.add(voice)
      ref = ref.music
    }
    const seq = ref.type === 'seq'
    if (seq) {
      verify(voice && ref.items.length === 1)
      take(/\{/y)
      ref = ref.items[0]
    }
    const musicRef = take(/\\([A-Za-z]+)/y)
    const stream = streams.get(ref.name)
    verify(ref.type === 'ref' && musicRef[1] === ref.name && assemblies.has(stream) && !staves.has(stream))
    if (seq) take(/\}/y)
    if (sim) take(/>>/y)
    const drums = node.context === 'DrumStaff'
    verify(model.measures.every(m => (m.bars[stream].mode === 'drum') === drums))
    const slots = drums ? undefined : sungNotes(model, stream)
    staff = { voice, slots, verses: [], start, ref: musicRef.index, assembly: ref.name, end: pos, parent, grouped }
    staves.set(stream, staff)
  }
  if (multiple) take(/>>/y)
  take(/\\layout\b/y)
  verify(used.size === defs.size && staves.size === streams.size)
  return { first, staves, voices, defs, streams }
}

function lyricMap(context, { sourceSpans = false } = {}) {
  const result = new Map()
  try {
    for (const [stream, staff] of locate(context, sourceSpans).staves) {
      // Even a completely silent accompaniment is a known, text-free
      // destination. Editing it cannot move a singer's syllables.
      result.set(stream, { slots: staff.slots || [], verses: staff.verses.map(v => v.data) })
    }
  } catch (error) {
    if (error.code !== 'unsupported_edit') throw error
  }
  return result
}

function changedItems(change, existing, count, index) {
  const { text, value, hyphen, extender } = change
  let items
  if (text !== undefined) {
    if (value !== undefined || hyphen !== undefined || extender !== undefined ||
        typeof text !== 'string') badText()
    try { items = parseVerse(text) } catch { badText() }
    if (!items.some(item => item.value)) badText()
    if (items.length > count) invalid('Use one syllable per sung note, with _ to skip a note.')
    while (items.length < count) items.push({ value: '' })
  } else {
    if (!validSyllable(value) || (!existing && !value)) invalid('Enter a single syllable of up to 80 characters.')
    if (![hyphen, extender].every(v => v === undefined || typeof v === 'boolean') ||
        (hyphen && extender) || (!value && (hyphen || extender))) invalid('Choose either a hyphen or an extender.')
    items = existing ? existing.data.items.slice() : Array.from({ length: count }, () => ({ value: '' }))
    const old = items[index]
    const item = { value }
    if (value && (hyphen ?? (!extender && old.hyphen))) item.hyphen = true
    if (value && (extender ?? (!hyphen && old.extender))) item.extender = true
    items[index] = item
  }
  try { writtenVerse(items) } catch { badText() }
  return items
}

function addVerse(source, score, staff, text) {
  const eol = source.includes('\r\n') ? '\r\n' : '\n'
  const indent = /^[ \t]*/.exec(source.slice(source.lastIndexOf('\n', staff.start - 1) + 1, staff.start))[0]
  const inner = staff.grouped ? indent : indent + '  '
  const free = base => !score.defs.has(base) && !score.streams.has(base)
  const name = names.map(n => 'verse' + n).find(free) || names.map(n => 'song' + n).find(free)
  verify(name)
  let voice = staff.voice
  if (!voice) {
    voice = 'singer'
    for (let n = 2; score.voices.has(voice); n++) voice = 'singer' + n
  }
  const line = '\\new Lyrics \\lyricsto "' + voice + '" \\' + name
  let at = staff.verses.at(-1)?.end ?? staff.end
  // Keep the preceding staff or verse's trailing comment on its own line.
  const comment = /[ \t]*%[^\r\n]*/y
  comment.lastIndex = at
  if (comment.test(source)) at = comment.lastIndex
  const body = (staff.grouped ? '' : '<<' + eol + inner) + source.slice(staff.start, staff.ref) +
    (staff.voice ? '' : '\\new Voice = "' + voice + '" ') + source.slice(staff.ref, at) +
    eol + inner + line + (staff.grouped ? '' : eol + indent + '>>')
  return source.slice(0, score.first) + name + ' = \\lyricmode { ' + text + ' }' + eol +
    source.slice(score.first, staff.start) + body + source.slice(at)
}

function removeVerse(source, verse) {
  function span({ start, end }) {
    // Keep trailing comments in place. Comments inside a definition or
    // context cannot safely be discarded along with the verse.
    verify(!source.slice(start, end).replace(/"(?:\\.|[^"\\\r\n])*"/g, '').includes('%'))
    const begin = source.lastIndexOf('\n', start - 1) + 1
    const stop = source.indexOf('\n', end)
    if (stop >= 0 && /^[ \t]*$/.test(source.slice(begin, start)) && /^[ \t]*\r?$/.test(source.slice(end, stop)))
      return { start: begin, end: stop + 1 }
    return { start, end }
  }
  const def = span(verse.def), ref = span(verse)
  return source.slice(0, def.start) + source.slice(def.end, ref.start) + source.slice(ref.end)
}

function replaceVerse(source, verse, items) {
  const chunks = []
  let pos = 0
  for (const [i, { start, wordEnd, end }] of verse.spans.entries()) {
    const old = verse.data.items[i], next = items[i]
    chunks.push(source.slice(pos, start), old.value === next.value ? source.slice(start, wordEnd)
      : writtenVerse([{ value: next.value }]))
    chunks.push(old.hyphen === next.hyphen && old.extender === next.extender ? source.slice(wordEnd, end)
      : next.hyphen ? ' --' : next.extender ? ' __' : '')
    pos = end
  }
  if (items.length > verse.spans.length) {
    const at = verse.spans.at(-1)?.end ?? verse.def.close
    chunks.push(source.slice(pos, at), ' ', writtenVerse(items.slice(verse.spans.length)))
    pos = at
  }
  chunks.push(source.slice(pos))
  return chunks.join('')
}

function editLyrics(context) {
  const { source, model, change } = context
  const { stream, bar, index, verse, remove } = change
  if (change.action !== 'lyrics' || !Number.isSafeInteger(verse) || verse < 1 ||
      ![undefined, true, false].includes(remove) || change.to !== undefined || change.markIndex !== undefined ||
      (remove && [change.text, change.value, change.hyphen, change.extender].some(v => v !== undefined)))
    invalid('Choose a single verse.')
  if (verse > names.length) invalid('A staff can hold up to eight editable verses.')
  const focus = focusAt(model, change)
  const score = locate(context)
  const staff = score.staves.get(stream)
  verify(staff?.slots)
  const at = staff.slots.findIndex(slot => slot.bar === bar && slot.index === index)
  if (at < 0) invalid('Select a sung note for the syllable.')
  const existing = staff.verses[verse - 1]
  if (!existing && (remove || verse !== staff.verses.length + 1))
    invalid('Choose an existing verse or the next verse.')
  if (remove) return { source: removeVerse(source, existing), focus }
  const items = changedItems(change, existing, staff.slots.length, at)
  const result = existing ? replaceVerse(source, existing, items) : addVerse(source, score, staff, writtenVerse(items))
  return { source: result, focus }
}

module.exports = { lyricMap, editLyrics, sungNotes, locateLyrics: locate }
