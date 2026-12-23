'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { guitarShapes, guitarPitches } = require('../renderer/guitar-shapes.js')

const tuning = [40, 45, 50, 55, 59, 64]
const classes = notes => new Set(notes.map(note => note % 12))

function verify(keys) {
  const grips = guitarShapes(keys)
  assert.ok(grips.length > 0 && grips.length <= 5, keys.join(' '))
  assert.equal(new Set(grips.map(shape => shape.join(','))).size, grips.length)
  for (const shape of grips) {
    assert.equal(shape.length, 6)
    assert.ok(shape.every(fret => Number.isInteger(fret) && fret >= -1 && fret <= 12))
    const notes = shape.flatMap((fret, i) => fret === -1 ? [] : tuning[i] + fret)
    assert.deepEqual(guitarPitches(shape), notes)
    assert.equal(Math.min(...notes) % 12, keys[0] % 12)
    assert.equal(notes[0], Math.min(...notes))
    assert.deepEqual(classes(notes), classes(keys))
    const stops = shape.filter(fret => fret > 0)
    if (!stops.length) continue
    const low = Math.min(...stops)
    assert.ok(Math.max(...stops) - low <= 3)
    // Five or six stopped strings must admit a barre that frees enough
    // fingers without covering an open string or filling a muted gap.
    if (stops.length > 4) {
      const groups = shape.map(f => f < low ? ' ' : f === low ? 'x' : '.').join('').split(' ')
      assert.ok(groups.some(group => group.replaceAll('.', '').length >= stops.length - 3))
    }
  }
  return grips
}

test('prefer familiar open chords and compact moveable shapes, low string first', () => {
  for (const [label, notes, first] of [
    ['G7', [55, 59, 62, 65], [3, 2, 0, 0, 0, 1]],
    ['C', [60, 64, 67], [-1, 3, 2, 0, 1, 0]],
    ['Dm7', [50, 53, 57, 60], [-1, -1, 0, 2, 1, 1]],
    ['Am', [57, 60, 64], [-1, 0, 2, 2, 1, 0]],
    ['A7', [57, 61, 64, 67], [-1, 0, 2, 0, 2, 0]],
    ['Em', [52, 55, 59], [0, 2, 2, 0, 0, 0]],
    ['F', [53, 57, 60], [1, 3, 3, 2, 1, 1]],
    ['Bm', [59, 62, 66], [-1, 2, 4, 4, 3, 2]],
    ['C5', [60, 67], [-1, 3, 5, 5, -1, -1]],
  ]) assert.deepEqual(verify(notes)[0], first, label)
})

test('slash bass and octave doublings survive register changes without mutating input or sharing results', () => {
  assert.deepEqual(verify([52, 60, 64, 67])[0], [0, 3, 2, 0, 1, 0])
  assert.deepEqual(verify([55, 60, 64, 67])[0], [3, 3, 2, 0, 1, 0])
  assert.deepEqual(verify([54, 57, 62])[0], [2, 0, 0, 2, 3, 2])
  const notes = Object.freeze([24, 48, 52, 55, 60, 64, 67, 72])
  const first = verify(notes)
  assert.equal(first.length, 5)
  assert.deepEqual(first, guitarShapes([120, 124, 127]))
  first[0].fill(-1)
  assert.deepEqual(guitarShapes(notes)[0], [-1, 3, 2, 0, 1, 0])
})

test('all inversions of common triads and seventh chords cover the exact classes in all twelve keys', () => {
  for (const chord of [[0, 4, 7], [0, 3, 7], [0, 4, 7, 10], [0, 4, 7, 11], [0, 3, 7, 10], [0, 3, 6, 10], [0, 3, 6, 9]]) {
    for (let i = 0; i < chord.length; i++) {
      const inversion = chord.slice(i).concat(chord.slice(0, i).map(n => n + 12))
      for (let root = 48; root < 60; root++) verify(inversion.map(n => root + n))
    }
  }
})

test('retain all extensions, rejecting unplayable covers rather than silently dropping a tone', () => {
  verify([60, 64, 67, 70, 74])
  assert.deepEqual(verify([40, 45, 50, 55, 60, 65])[0], [0, 0, 0, 0, 1, 1])
  assert.deepEqual(verify(tuning)[0], [0, 0, 0, 0, 0, 0])
  assert.deepEqual(guitarShapes([60, 61, 62, 63, 64, 65]), [])
  assert.deepEqual(guitarShapes([60, 64, 67, 70, 74, 77, 81]), [])
})

test('empty, unordered and malformed MIDI inputs return no suggestion', () => {
  for (const keys of [null, undefined, {}, '', 'C', [], [64, 60, 67], [-1, 60], [60, 128], [60, 64.5],
    [NaN, 60], [60, Infinity], ['60', 64], [60, , 67], Array(10000)]) {
    assert.deepEqual(guitarShapes(keys), [])
  }
})

test('audition uses actual string octaves, ignores mutes and preserves doubled notes', () => {
  assert.deepEqual(guitarPitches([3, 2, 0, 0, 0, 1]), [43, 47, 50, 55, 59, 65])
  assert.deepEqual(guitarPitches([-1, 3, 2, 0, 1, 0]), [48, 52, 55, 60, 64])
  assert.deepEqual(guitarPitches([-1, -1, 0, 2, 1, 1]), [50, 57, 60, 65])
  assert.deepEqual(guitarPitches([12, 0, 2, -1, -1, -1]), [45, 52, 52])
  for (const shape of [null, [], '320001', [-1, -1, -1, -1, -1, -1], [0, 0, 0, 0, 0], Array(6),
    [0, 0, 0, 0, 0, 13], [-2, 0, 0, 0, 0, 0], [1, 2, 3.5, 0, 0, 0], [1, 2, '0', 0, 0, 0]]) {
    assert.deepEqual(guitarPitches(shape), [])
  }
})
