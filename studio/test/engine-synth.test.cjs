'use strict'

// Renders short MIDI files with the supplied sound bank. No audio device is opened.
const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const { withEngine } = require('../engine-process.cjs')
const { exportScore } = require('../engine.cjs')
const { renderPCM } = require('../engine-synth.cjs')

const bank = path.join(__dirname, '../assets/MuseScore_General_HQ.sf3')
const options = { skip: !fs.existsSync(bank) && 'the sound bank is missing: npm run fetch:sounds' }
const render = midi => withEngine(null, ctx => renderPCM(ctx, midi, bank))

function track(events) {
  const data = Buffer.from([...events, 0, 0xff, 0x2f, 0])
  const header = Buffer.from('4d546864000000060000000100604d54726b00000000', 'hex')
  header.writeUInt32BE(data.length, 18)
  return Buffer.concat([header, data])
}

function peak(pcm, start = 0, end = pcm.length / 4) {
  let value = 0
  for (let i = start * 4; i < end * 4; i += 2) value = Math.max(value, Math.abs(pcm.readInt16LE(i)))
  return value
}

test('a piano score sounds in stereo at its full length', options, async () => {
  const source = fs.readFileSync(path.join(__dirname, '../templates/score.ly'), 'utf8')
  const piano = await render(await exportScore(source, 'midi'))
  assert.equal(piano.length % 4, 0)
  assert.ok(piano.length > 10 * 44100 * 4 && piano.length < 13 * 44100 * 4)
  assert.ok(peak(piano) > 1000 && peak(piano) <= 31000)
  assert.ok(piano.some((_, i) => !(i % 4) && piano.readInt16LE(i) !== piano.readInt16LE(i + 2)))
})

test('the pedal holds a note, and expression and pitch bend still change it', options, async () => {
  // Expression is muted after half a second, then restored with a pitch bend.
  const held = await render(track([0, 0xb0, 64, 127, 0, 0x90, 60, 110, 48, 0x80, 60, 0,
    48, 0xb0, 11, 0, 48, 0xb0, 11, 127, 0, 0xe0, 127, 127, 48, 0xb0, 64, 0]))
  assert.equal(peak(held, 22050, 33075), 0)
  assert.ok(peak(held, 33075, 44100) > 100)
})

test('all General MIDI programs and drum keys sound', options, async () => {
  const events = [0, 0x90, 60, 1, 24, 0x80, 60, 0]
  for (let p = 0; p < 128; p++) events.push(0, 0xc0, p, 0, 0x90, 60, 96, 24, 0x80, 60, 0)
  for (let key = 35; key <= 81; key++) events.push(0, 0x99, key, 100, 24, 0x89, key, 0)
  const gm = await render(track(events))
  assert.ok(peak(gm, 0, 16 * 44100) > 1000 && peak(gm, 18 * 44100) > 1000)
})

test('too long music, another file as sound bank and a damaged plan are refused', options, async () => {
  await assert.rejects(render(track([0x90, 0x80, 0, 0xb0, 7, 100])), { code: 'midi_too_long' })
  await withEngine(null, async ctx => {
    const midi = track([0, 0x90, 60, 100, 48, 0x80, 60, 0])
    await assert.rejects(renderPCM(ctx, midi, __filename), { code: 'soundfont_missing' })
    await assert.rejects(ctx.run(['audio', 'mix'], Buffer.from('AOS1'), { max: 4 }), { code: 'synth_failed' })
    await assert.rejects(ctx.run(['audio', 'mp3'], Buffer.alloc(3), { max: 4 }), { code: 'encode_failed' })
  })
})
