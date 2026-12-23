'use strict'

// Each pitched staff needs a General MIDI sound even when it has no printed
// name. Drum staves use percussion notation and no pitched sound or key.
function staff(id, name, short, sound, clef = 'treble', instrument) {
  return { id, name, short, sound, clef, instrument }
}

function players(count, id, name, short, sound, clef) {
  return ['One', 'Two', 'Three', 'Four'].slice(0, count).map((suffix, index) =>
    staff(id + suffix, name + ' ' + (index + 1), short + ' ' + (index + 1), sound, clef))
}

const piano = {
  name: 'Piano', short: 'Pno.', sound: 'acoustic grand',
  hands: [{ id: 'upper', clef: 'treble' }, { id: 'lower', clef: 'bass' }],
}
const violin = staff('violinPart', 'Violin', 'Vln.', 'violin')
const cello = staff('celloPart', 'Cello', 'Vc.', 'cello', 'bass')
const bassClef = '"bass_8"'

// Arrays nested inside an ensemble are bracketed staff groups.
const ensembles = {
  empty: [staff('melody', null, null, 'acoustic grand')],
  piano: [piano],
  quartet: [[
    staff('violinOne', 'Violin I', 'Vln. I', 'violin'),
    staff('violinTwo', 'Violin II', 'Vln. II', 'violin'),
    staff('violaPart', 'Viola', 'Vla.', 'viola', 'alto'),
    cello,
  ]],
  orchestra: [
    [
      staff('piccolo', 'Piccolo', 'Picc.', 'piccolo'),
      ...players(2, 'flute', 'Flute', 'Fl.', 'flute'),
      ...players(2, 'oboe', 'Oboe', 'Ob.', 'oboe'),
      staff('englishHorn', 'English Horn', 'E. Hn.', 'english horn'),
      ...players(2, 'clarinet', 'Clarinet', 'Cl.', 'clarinet'),
      staff('bassClarinet', 'Bass Clarinet', 'B. Cl.', 'clarinet', 'bass', 'wind.reed.clarinet.bass'),
      ...players(2, 'bassoon', 'Bassoon', 'Bn.', 'bassoon', 'bass'),
    ],
    [
      ...players(4, 'horn', 'Horn', 'Hn.', 'french horn'),
      ...players(3, 'trumpet', 'Trumpet', 'Tpt.', 'trumpet'),
      ...players(2, 'trombone', 'Trombone', 'Tbn.', 'trombone', 'bass'),
      staff('bassTrombone', 'Bass Trombone', 'B. Tbn.', 'trombone', 'bass', 'brass.trombone.bass'),
      staff('tubaPart', 'Tuba', 'Tba.', 'tuba', 'bass'),
    ],
    [
      staff('timpaniPart', 'Timpani', 'Timp.', 'timpani', 'bass'),
      { id: 'cymbalPart', name: 'Cymbals', short: 'Cym.', drums: true },
      { id: 'bassDrumPart', name: 'Bass Drum', short: 'B. D.', drums: true },
    ],
    [
      staff('violinsOne', 'Violins I', 'Vln. I', 'violin'),
      staff('violinsTwo', 'Violins II', 'Vln. II', 'violin'),
      staff('violas', 'Violas', 'Vla.', 'viola', 'alto'),
      staff('cellos', 'Cellos', 'Vc.', 'cello', 'bass'),
      staff('basses', 'Contrabasses', 'Cb.', 'contrabass', bassClef),
    ],
  ],
  'violin-piano': [violin, piano],
  'cello-piano': [cello, piano],
  jazz: [
    [
      staff('trumpetPart', 'Trumpet', 'Tpt.', 'trumpet'),
      staff('tenorSax', 'Tenor Saxophone', 'T. Sax.', 'tenor sax'),
    ],
    piano,
    staff('bassPart', 'Upright Bass', 'Bass', 'acoustic bass', bassClef),
    { id: 'drumPart', name: 'Drum Kit', short: 'Dr.', drums: true },
  ],
}
const templates = Object.freeze([...Object.keys(ensembles), 'example'])

function renderPart(part, indent) {
  if (Array.isArray(part)) {
    return [indent + '\\new StaffGroup <<', ...part.flatMap(p => renderPart(p, indent + '  ')), indent + '>>']
  }
  const props = []
  if (part.name || part.short) props.push('instrumentName = "' + part.name + '"', 'shortInstrumentName = "' + part.short + '"')
  if (part.sound) props.push('midiInstrument = "' + part.sound + '"')
  const kind = part.hands ? 'PianoStaff' : part.drums ? 'DrumStaff' : 'Staff'
  const start = indent + '\\new ' + kind + ' \\with { ' + props.join(' ') + ' }'
  const lines = part.instrument ? [indent + '%@instrument ' + part.instrument] : []
  if (part.hands) {
    return [...lines, start + ' <<', ...part.hands.map(h => indent + '  \\new Staff \\' + h.id), indent + '>>']
  }
  lines.push(start + ' \\' + part.id)
  return lines
}

function emptyScore(key, title) {
  const parts = ensembles[key]
  const streams = parts.flat().flatMap(part => part.hands || [part])
  const lines = [
    '\\version "2.26.0"', '\\language "english"', '',
    '\\header {', '  title = "' + title + '"', '  tagline = ##f', '}', '',
  ]
  for (const stream of streams) {
    lines.push(stream.id + '.1 = ' + (stream.drums ? '\\drummode ' : '') + '{ R1 }')
  }
  for (const stream of streams) {
    const settings = stream.drums ? '' : '\\clef ' + stream.clef + ' \\key c \\major '
    const tempo = stream === streams[0] ? ' \\tempo 4 = 96' : ''
    lines.push('', stream.id + ' = {', '  ' + settings + '\\time 4/4' + tempo,
      '  \\' + stream.id + '.1 | \\bar "|."', '}')
  }
  lines.push('', '\\score {')
  if (parts.length === 1) lines.push(...renderPart(parts[0], '  '))
  else lines.push('  <<', ...parts.flatMap(p => renderPart(p, '    ')), '  >>')
  lines.push('  \\layout {}', '  \\midi {}', '}', '')
  return lines.join('\n')
}

module.exports = { templates, emptyScore, renderPart }
