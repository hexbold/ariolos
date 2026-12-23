'use strict'

// Builds large test scores from the project templates. The same name and bar
// count always give the same text, so two runs measure the same work.
const { emptyScore } = require('../templates.cjs')

const sizes = Object.freeze({ piano: 120, quartet: 200, orchestra: 400 })
const chords = [['c', 'e', 'g'], ['a', 'c', 'e'], ['f', 'a', 'c'], ['d', 'f', 'a'],
  ['g', 'b', 'd'], ['e', 'g', 'b'], ['a', 'c', 'e'], ['g', 'b', 'd']]
const scale = 'cdefgab'
const rhythms = [['4', '4', '4', '4'], ['8', '8', '8', '8', '4', '4'], ['4.', '8', '2'], ['2', '4', '8', '8'],
  ['16', '16', '16', '16', '8', '8', '4', '8', '8'], ['2', '2'], ['1']]

// Lowest octave that keeps a part on or near its staff. 3 is c, 4 is c'.
const octaves = { treble: 4, alto: 3, bass: 3, '"bass_8"': 2 }
function pitch(step) {
  const octave = Math.floor(step / 7)
  return scale[step % 7] + (octave < 3 ? ','.repeat(3 - octave) : "'".repeat(octave - 3))
}

function random(seed) {
  let state = seed
  return n => {
    state = (Math.imul(state, 1103515245) + 12345) >>> 0
    return Math.floor(state / 65536) % n
  }
}

// One bar for one staff: a stepwise line that starts on a chord note.
function melody(next, chord, octave, bar) {
  const rhythm = rhythms[next(rhythms.length)]
  let step = octave * 7 + scale.indexOf(chord[next(3)])
  const notes = rhythm.map((duration, i) => {
    if (i) step = Math.min(octave * 7 + 10, Math.max(octave * 7, step + next(5) - 2))
    return pitch(step) + duration
  })
  const slurred = notes.length > 1 && next(3) > 0
  if (bar % 8 === 0) notes[0] += ['\\p', '\\mf', '\\f'][next(3)]
  if (bar % 8 === 5 && notes.length > 1) {
    notes[0] += '\\<'
    notes[notes.length - 1] += '\\mf'
  }
  if (slurred) {
    notes[0] += '('
    notes[notes.length - 1] += ')'
  } else if (next(2)) notes[0] += '->'
  return notes.join(' ')
}

function accompaniment(chord, octave, bar) {
  const [a, b, c] = chord.map(name => octave * 7 + scale.indexOf(name)).sort((x, y) => x - y).map(pitch)
  if (bar % 4 === 3) return '<' + a + ' ' + c + '>1'
  return [a, c, b, c, a, c, b, c].map((p, i) => p + '8' + (i === 0 ? '(' : i === 7 ? ')' : '')).join(' ')
}

function buildScore(kind, bars = sizes[kind]) {
  if (!Object.hasOwn(sizes, kind)) throw new Error('Choose ' + Object.keys(sizes).join(', ') + '.')
  let source = emptyScore(kind, 'Large ' + kind)
  const streams = Array.from(source.matchAll(/^([a-zA-Z]+)\.1 = (\\drummode )?\{ R1 \}$/gm), m => ({ id: m[1], drums: !!m[2] }))
  const rows = streams.map(({ id, drums }, n) => {
    const next = random(1000 + n)
    const clef = new RegExp('^' + id + ' = \\{\\n  \\\\clef (\\S+)', 'm').exec(source)?.[1]
    // An orchestra rests a lot. The strings, at the end, nearly always play.
    const busy = kind !== 'orchestra' || n >= streams.length - 5 ? 8 : 4
    return Array.from({ length: bars }, (_, i) => {
      // A section of eight bars plays or rests as a whole.
      const section = (Math.floor(i / 8) * 5 + n * 3) % 8 < busy
      if (!section) return 'R1'
      if (drums) return i % 2 ? 'cymc4 r4 r2' : 'bd4 r4 bd4 r4'
      const chord = chords[i % chords.length]
      const octave = octaves[clef]
      return id === 'lower' ? accompaniment(chord, octave, i) : melody(next, chord, octave, i)
    })
  })
  const music = Array.from({ length: bars }, (_, i) => streams.map(({ id, drums }, n) =>
    id + '.' + (i + 1) + ' = ' + (drums ? '\\drummode ' : '') + '{ ' + rows[n][i] + ' }').join('\n')).join('\n\n')
  const first = source.indexOf(streams[0].id + '.1 = ')
  const end = source.indexOf('\n\n', first)
  source = source.slice(0, first) + music + source.slice(end)
  for (const { id } of streams) {
    const refs = Array.from({ length: bars }, (_, i) => '\\' + id + '.' + (i + 1) + ' |')
    const lines = []
    for (let i = 0; i < bars; i += 8) lines.push('  ' + refs.slice(i, i + 8).join(' '))
    source = source.replace('  \\' + id + '.1 | \\bar "|."', () => lines.join('\n') + ' \\bar "|."')
  }
  return source
}

module.exports = { buildScore, sizes }
