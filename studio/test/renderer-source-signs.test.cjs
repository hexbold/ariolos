'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { emptyScore } = require('../templates.cjs')
const { editScore, listEvents } = require('../edit.cjs')
const { openEditor } = require('./renderer-fixture.cjs')

test('source navigation selects the exact clef, rehearsal, syllable and connector in either direction', async t => {
  const title = '\\sectionLabel "Zum \\"Lied\\""'
  const notes = "c'4 d'4 \\clef bass e4 f4"
  let source = emptyScore('empty', 'Chor 🎵')
    .replace('melody.1 = { R1 }', '% \\clef bass Gu -- ten __ ' + title + '\nmelody.1 = { ' + notes + ' }')
    .replace('\\melody.1 |', title + ' \\melody.1 |')
    .replaceAll('\n', '\r\n')
  for (const [i, text] of ['Gu-ten _ Tag', '"mein Herz" __ _ Tag singt'].entries()) {
    source = (await editScore(source, { action: 'lyrics', stream: 'melody', bar: '1', index: 0,
      verse: i + 1, text })).source
  }
  const spans = await listEvents(source, { sourceSpans: true })
  assert.deepEqual(spans.map(({ sourceSpan, ...event }) => event), await listEvents(source))
  const { $, window, until, read, editor, tool, session } = await openEditor(t, source)
  const normalized = source.replaceAll('\r\n', '\n')
  const history = await session.historyState()
  function open() {
    $('#sourceToggle').click()
    const area = $('#sourceText')
    assert.equal(area.value, normalized)
    return area
  }
  function locate(area, start, end = start) {
    area.setSelectionRange(start, end)
    area.dispatchEvent(new window.Event('select'))
    return !$('#sourceShow').disabled
  }
  let area = open()
  assert.equal(locate(area, normalized.indexOf(title)), false)
  assert.equal(locate(area, normalized.indexOf('\\clef bass')), false)
  const gap = normalized.indexOf('ten _ Tag') + 4
  assert.equal(locate(area, gap), false)
  const verse = normalized.indexOf('Gu -- ten _ Tag')
  const other = normalized.indexOf('"mein Herz" __ _ Tag')
  assert.ok(verse >= 0 && other > verse)
  for (const [token, at, index, label] of [
    [title, normalized.lastIndexOf(title), 0, 'Zum "Lied"'],
    ['\\clef treble', normalized.lastIndexOf('\\clef treble'), 0],
    ['\\clef bass', normalized.lastIndexOf('\\clef bass'), 2],
    ['Gu', verse, 0],
    ['--', normalized.indexOf('--', verse), 0],
    ['Tag', normalized.indexOf('Tag', verse), 3],
    ['Tag', normalized.indexOf('Tag', other), 2],
    ['"mein Herz"', other, 0],
    ['__', normalized.indexOf('__', other), 0],
  ]) {
    assert.equal(locate(area, at, at + token.length), true, token)
    $('#sourceShow').click()
    await until(() => !$('#modal').open && $('.markBox') && editor.editPoint()?.index === index, token)
    if (label) assert.equal(tool('changeSignature').textContent, label)
    area = open()
    assert.equal(area.selectionStart, at, token)
    assert.equal(area.selectionEnd, at + token.length, token)
    assert.equal(area.value.slice(area.selectionStart, area.selectionEnd), token)
  }
  assert.equal(locate(area, verse, verse + 'Gu -- ten'.length), false)
  area.value += ' '
  area.dispatchEvent(new window.Event('input'))
  assert.equal(locate(area, verse), false)
  assert.equal(await read(), source)
  assert.deepEqual(await session.historyState(), history)
})
