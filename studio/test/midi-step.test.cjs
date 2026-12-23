'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')

async function keyboard(t, options = {}) {
  const { midiStep } = await import('../renderer/midi-step.js')
  t.mock.timers.enable({ apis: ['Date', 'setTimeout'] })
  const keys = [], steps = [], errors = []
  const { receive, reset } = midiStep({
    onKey: (note, velocity) => keys.push([note, velocity]),
    onStep: chord => steps.push(chord),
    onError: reason => errors.push(reason),
    ...options,
  })
  const on = (midi, velocity = 80, channel = 1) => receive(Uint8Array.of(0x90 + channel - 1, midi, velocity))
  const off = (midi, channel = 1) => receive([0x80 + channel - 1, midi, 64])
  const tick = ms => t.mock.timers.tick(ms)
  return { receive, reset, on, off, tick, keys, steps, errors }
}

test('key feedback is immediate, held notes form one numerically sorted step at the first attack + 65 ms', async t => {
  const { on, off, keys, steps, tick } = await keyboard(t)
  on(100, 1)
  on(60, 127)
  tick(64)
  on(9, 52)
  assert.deepEqual(keys, [[100, 1], [60, 127], [9, 52]])
  assert.deepEqual(steps, [])
  tick(1)
  assert.deepEqual(steps, [[9, 60, 100]])
  off(60)
  on(100, 0)
  off(9)
  assert.deepEqual(keys.slice(3), [[60, 0], [100, 0], [9, 0]])
  tick(1000)
  assert.deepEqual(steps, [[9, 60, 100]])
})

test('a short release, velocity-zero note-on and repeated attack each separate fast steps', async t => {
  const { on, off, tick, steps } = await keyboard(t)
  on(60)
  on(64)
  off(64)
  assert.deepEqual(steps, [[60, 64]])
  on(62)
  on(62, 0)
  on(65)
  on(65)
  assert.deepEqual(steps, [[60, 64], [62], [65]])
  // Releasing an earlier held pitch must not split this chord.
  off(60)
  on(69)
  tick(65)
  assert.deepEqual(steps, [[60, 64], [62], [65], [65, 69]])
})

test('the first attack reserves the step before a duration change and the next rest', async t => {
  const written = [], pending = []
  let queue = Promise.resolve(), duration = '4', entering = true
  const { on, off, tick } = await keyboard(t, {
    windowMs: 160,
    onStart(keys) {
      if (!entering) return
      pending.push(keys)
      queue = queue.then(async () => written.push([await keys, duration]))
    },
  })
  on(67)
  assert.equal(pending.length, 1)
  queue = queue.then(() => { duration = '8'; written.push(['rest', duration]) })
  tick(90)
  on(60)
  on(64)
  tick(69)
  assert.equal(pending.length, 1)
  assert.deepEqual(written, [])
  tick(1)
  on(62)
  off(62)
  assert.equal(pending.length, 2)
  await queue
  assert.deepEqual(written, [[[60, 64, 67], '4'], ['rest', '8'], [[62], '8']])
  // Previewing a held key must not write it if input starts mid-window.
  entering = false
  on(69)
  entering = true
  tick(160)
  assert.equal(pending.length, 2)
})

test('queued MIDI messages retain their attack times and resolve once per new step', async t => {
  const pending = []
  const { receive, tick } = await keyboard(t, { onStart: p => pending.push(p) })
  receive([0x90, 60, 70], 100)
  receive([0x90, 64, 70], 130)
  receive([0x90, 67, 70], 165)
  receive([0x90, 67, 70], 170)
  receive([0x91, 69, 70], 171)
  assert.equal(pending.length, 4)
  tick(65)
  assert.deepEqual(await Promise.all(pending), [[60, 64], [67], [67], [69]])
})

test('silent resets, panic and overflow settle the reserved step with null and unblock later work', async t => {
  const pending = []
  const { on, off, receive, tick, reset, errors, steps } = await keyboard(t, {
    onStart: p => pending.push(p), channel: 2,
  })
  on(62, 80, 1)
  receive([0x91, 60, 0])
  assert.equal(pending.length, 0)
  for (const cancel of [reset, () => receive([0xff]), () => receive([0xb1, 120, 0]), () => receive([0xb1, 123, 0])]) {
    on(60, 80, 2)
    on(64, 80, 2)
    cancel()
    assert.equal(pending.length, 1)
    assert.equal(await pending.shift(), null)
  }
  for (let midi = 60; midi < 75; midi++) on(midi, 70, 2)
  assert.equal(pending.length, 1)
  assert.equal(await pending.shift(), null)
  assert.deepEqual(errors, ['limit'])
  off(64, 2)
  tick(1000)
  assert.deepEqual(steps, [])
  on(80, 70, 2)
  off(80, 2)
  assert.deepEqual(await pending.shift(), [80])
  assert.deepEqual(steps, [[80]])
})

test('immediate input reports a promise per attack, including synchronous cancellation', async t => {
  const pending = []
  const { on, reset, steps } = await keyboard(t, {
    windowMs: 0,
    onStart(p) {
      pending.push(p)
      if (pending.length === 2) reset()
    },
  })
  on(67)
  on(60)
  on(69)
  assert.deepEqual(await Promise.all(pending), [[67], null, [69]])
  assert.deepEqual(steps, [[67], [69]])
})

test('a custom window separates slow notes even when its timer is delayed, zero disables grouping', async t => {
  const { on, tick, steps } = await keyboard(t, { windowMs: 20 })
  on(60)
  tick(20)
  on(62)
  t.mock.timers.setTime(60)
  on(64)
  assert.deepEqual(steps, [[60], [62]])
  tick(19)
  on(67)
  tick(1)
  assert.deepEqual(steps, [[60], [62], [64, 67]])
  const { midiStep } = await import('../renderer/midi-step.js')
  const single = midiStep({ windowMs: 0, onStep: notes => steps.push(notes) })
  single.receive([0x90, 0, 1])
  single.receive([0x90, 127, 127])
  assert.deepEqual(steps.slice(3), [[0], [127]])
})

test('omni input separates channels and releases a shared key only after the last channel', async t => {
  const { on, off, receive, tick, steps, keys } = await keyboard(t)
  on(60, 90, 1)
  on(60, 85, 16)
  off(60, 1)
  on(64, 96, 16)
  receive([0xb0, 123, 0])
  assert.deepEqual(steps, [[60]])
  assert.deepEqual(keys, [[60, 90], [60, 85], [64, 96]])
  tick(65)
  assert.deepEqual(steps, [[60], [60, 64]])
  receive([0xbf, 120, 0])
  assert.deepEqual(keys.slice(3), [[60, 0], [64, 0]])
})

test('single-channel input ignores other channels, pedals, active sensing, clocks and malformed packets', async t => {
  const { receive, on, off, tick, keys, steps, errors } = await keyboard(t, { channel: 16 })
  on(64, 26, 16)
  on(62)
  off(64, 15)
  for (const data of [
    [0xb0, 123, 0], [0xbf, 64, 127], [0xaf, 64, 120], [0xef, 1, 2], [0xf8], [0xfe],
    [0x9f, 60], [0x9f, 60, 64, 61], [0x9f, 128, 1], [0x9f, -1, 80], [0x9f, 61.5, 80],
    [0x9f, 60, 128], [0x9f, 60, NaN], [0x19f, 60, 1], ['159', 65, 100], [], null, {},
  ]) receive(data)
  on(68, 87, 16)
  tick(65)
  assert.deepEqual(keys, [[64, 26], [68, 87]])
  assert.deepEqual(steps, [[64, 68]])
  assert.deepEqual(errors, [])
})

test('disconnect, MIDI reset and panic clear both held and pending keys without committing', async t => {
  const { receive, on, tick, reset, steps, keys } = await keyboard(t)
  for (const cancel of [reset, () => receive([0xff]), () => receive([0xb0, 120, 0]), () => receive([0xb0, 123, 0])]) {
    on(64)
    tick(10)
    on(60)
    cancel()
    reset()
    assert.deepEqual(keys.splice(0), [[64, 80], [60, 80], [64, 0], [60, 0]])
    tick(100)
    assert.deepEqual(steps, [])
  }
  on(65)
  tick(65)
  reset()
  assert.deepEqual(steps, [[65]])
  assert.deepEqual(keys, [[65, 80], [65, 0]])
})

test('twelve distinct pitches fit, an oversized chord reports once and never emits a partial step', async t => {
  const { on, tick, reset, errors, steps } = await keyboard(t)
  const chord = Array.from({ length: 12 }, (_, i) => 60 + i)
  for (const midi of chord) on(midi)
  tick(65)
  reset()
  assert.deepEqual(steps, [chord])
  assert.deepEqual(errors, [])
  for (const midi of [...chord, 72, 73, 74]) on(midi)
  assert.deepEqual(errors, ['limit'])
  tick(65)
  on(75)
  tick(65)
  assert.deepEqual(steps, [chord, [75]])
})

test('invalid channel and window settings cannot accidentally enable all inputs', async () => {
  const { midiStep } = await import('../renderer/midi-step.js')
  for (const channel of [-1, 17, 1.5, '1']) assert.throws(() => midiStep({ channel }), RangeError)
  for (const windowMs of [-1, NaN, Infinity, '65']) assert.throws(() => midiStep({ windowMs }), RangeError)
})
