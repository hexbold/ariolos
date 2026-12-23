'use strict'

// Engrave the palette once per session, independently of any open project.
// Pass only the numeric glyph paths of the fixed test score to the client.
const { articulations, articulationToken } = require('./expressions.cjs')
const { emptyScore } = require('./templates.cjs')
const { engrave } = require('./engine.cjs')

function preview(path) {
  const values = path.match(/-?\d+(?:\.\d+)?/g)?.map(Number)
  if (!values || values.length % 2 || values.length > 10000 || !values.every(Number.isFinite)) return
  const x = values.filter((_, n) => n % 2 === 0)
  const y = values.filter((_, n) => n % 2 === 1)
  const width = Math.max(...x) - Math.min(...x), height = Math.max(...y) - Math.min(...y)
  const size = Math.max(width, height, 1.65) * 1.12
  const box = [Math.min(...x) + (width - size) / 2, Math.min(...y) + (height - size) / 2, size, size]
  return '<svg xmlns="http://www.w3.org/2000/svg" viewBox="' + box.join(' ') + '"><path d="' + path + '"/></svg>'
}

async function markingPreviews() {
  const entries = Array.from(articulations.values())
  const bars = entries.map((value, i) => 'melody.' + (i + 1) + " = { c'1" + articulationToken(value, '^') + ' }')
  const refs = entries.map((_, i) => '\\melody.' + (i + 1) + ' |')
  const source = emptyScore('empty', 'Ariolos')
    .replace('melody.1 = { R1 }', bars.join('\n')).replace('\\melody.1 |', refs.join(' '))
  const out = {}
  for (const { svg } of (await engrave(source)).pages) {
    const paths = new Map(Array.from(svg.matchAll(/<path id="(\w+)" d="([MLCZ\d. -]+)"/g), m => [m[1], m[2]]))
    for (const [, id, bar] of svg.matchAll(/<use href="#(\w+)"[^>]*data-role="articulation" data-a="n:melody\.(\d+):0\/m0"/g)) {
      if (paths.has(id) && entries[bar - 1]) out[entries[bar - 1]] = preview(paths.get(id))
    }
  }
  return out
}

module.exports = { markingPreviews }
