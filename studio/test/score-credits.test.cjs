'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { editSettings, readSettings } = require('../score-settings.cjs')
const { previewEdit } = require('../session.cjs')
const { engrave, playback } = require('../engine.cjs')

const score = emptyScore('empty', 'Abendlied').replace('R1', "c'4 d'4 e'4 f'4")
const change = { action: 'settings', subtitle: 'Für eine Stimme', composer: 'Franz Schubert',
  poet: 'J. W. Goethe', opus: 'Op. 12 Nr. 3' }

// Page headers live in the native SVG's title groups, outside the list
// of selectable note anchors. Test their contents and relative positions.
function printed(svg, name, text) {
  const token = 'data-role="title" data-a="h:' + name + '" aria-label="' + text + '"'
  const at = svg.indexOf(token)
  assert.notEqual(at, -1, name)
  const position = /translate\(([\d.]+) ([\d.]+)\)/.exec(svg.slice(at, svg.indexOf('>', at)))
  assert.ok(position)
  return { x: Number(position[1]), y: Number(position[2]) }
}

test('one settings edit adds three native credits alongside the original title and composer', async () => {
  const original = score.replace('  tagline', '  composer = "Franz Schubert"\n  tagline')
  const { source, focus } = await previewEdit(original, change)
  assert.equal(focus, null)
  const { action, ...values } = change
  assert.deepEqual(await readSettings(source), { ...await readSettings(original), ...values })
  assert.equal((await editSettings(source, change)).source, source)
  assert.equal(source.split('melody.1 =')[1], original.split('melody.1 =')[1])
  assert.deepEqual((await playback(source)).midi, (await playback(original)).midi)
  const { svg } = (await engrave(source)).pages[0]
  const title = printed(svg, 'title', 'Abendlied')
  const subtitle = printed(svg, 'subtitle', change.subtitle)
  const poet = printed(svg, 'poet', change.poet)
  const composer = printed(svg, 'composer', change.composer)
  const opus = printed(svg, 'opus', change.opus)
  assert.ok(title.y < subtitle.y && subtitle.y < poet.y)
  assert.equal(poet.y, composer.y)
  assert.ok(poet.x < subtitle.x && subtitle.x < composer.x)
  assert.ok(opus.y > composer.y && opus.x > subtitle.x)

  const cleared = await previewEdit(source, { action, subtitle: '', poet: '', opus: '' })
  const page = (await engrave(cleared.source)).pages[0]
  assert.doesNotMatch(page.svg, /data-a="h:(subtitle|poet|opus)"/)
  printed(page.svg, 'title', 'Abendlied')
  printed(page.svg, 'composer', change.composer)
})

test('a single header patch preserves quoted commands, comments, other credits and CRLF byte for byte', async () => {
  const original = score.replace('  tagline', [
    '  % 🎵 poet = "Behalten" subtitle = "Behalten" opus = "Behalten"',
    '  subtitle = "opus = \\"X\\" % }"',
    '  poet   =  "N. N." % Text',
    '  opus = "D 42"',
    '  arranger = "N. N."',
    '  tagline',
  ].join('\n')).replaceAll('\n', '\r\n')
  const poet = 'Zoë "Z" 50% } \\time 6/8'
  const { source } = await previewEdit(original, { action: 'settings', poet })
  assert.equal(source, original.replace('  "N. N." % Text', '  ' + JSON.stringify(poet) + ' % Text'))
  assert.equal((await readSettings(source)).poet, poet)
  assert.equal((await readSettings(source)).subtitle, 'opus = "X" % }')
  const { svg } = (await engrave(source)).pages[0]
  printed(svg, 'poet', poet.replaceAll('"', '&quot;'))
})

test('duplicate fields stay read-only and edits to the other credits still work', async () => {
  const original = score.replace(/\\header \{[^}]*}/, '\\header { subtitle = "A" subtitle = "B" tagline = ##f }')
  assert.equal((await readSettings(original)).subtitle, null)
  await assert.rejects(editSettings(original, change), { code: 'unsupported_edit' })
  const { source } = await previewEdit(original, { action: 'settings', poet: 'Anna', opus: 'Op. 7' })
  assert.equal(source, original.replace('tagline', 'poet = "Anna" opus = "Op. 7" tagline'))
})

test('new credit fields only accept well-formed single-line strings', async () => {
  for (const name of ['subtitle', 'poet', 'opus']) {
    for (const value of ['one\ntwo', '\u2028', '\u0000', '\ud800', 42, false]) {
      await assert.rejects(editSettings(score, { action: 'settings', [name]: value }), { code: 'invalid_edit' })
    }
  }
})
