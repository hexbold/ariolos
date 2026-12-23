'use strict'

const { promises: fs } = require('node:fs')
const path = require('node:path')
const { EngineError, MiB, executable } = require('./engine-process.cjs')

const rate = 44100
const maxAudio = 128 * MiB
const audioTimeout = 240_000

async function exists(file) {
  try { return (await fs.stat(file)).isFile() }
  catch (error) {
    if (error.code === 'ENOENT' || error.code === 'ENOTDIR') return false
    throw error
  }
}

// The sound bank of npm run fetch:sounds, or another one the user has chosen.
async function soundfont() {
  const own = process.env.ARIOLOS_HQ_SOUNDFONT
  if (own) {
    if (!path.isAbsolute(own) || !/\.sf[23]$/i.test(own) || !(await exists(own))) {
      throw new EngineError('soundfont_missing', 'ARIOLOS_HQ_SOUNDFONT must point to a readable .sf2 or .sf3 file.')
    }
    return { file: own, own: true }
  }
  const file = path.join(__dirname, 'assets/MuseScore_General_HQ.sf3')
  if (await exists(file)) return { file }
  throw new EngineError('soundfont_missing', 'The sound bank is missing. Run npm run fetch:sounds in studio/.')
}

function wav(pcm) {
  if (!pcm.length || pcm.length % 4) throw new EngineError('synth_failed', 'Invalid stereo audio.')
  const header = Buffer.alloc(44)
  header.write('RIFF', 0)
  header.writeUInt32LE(pcm.length + 36, 4)
  header.write('WAVEfmt ', 8)
  header.writeUInt32LE(16, 16)
  header.writeUInt16LE(1, 20)
  header.writeUInt16LE(2, 22)
  header.writeUInt32LE(rate, 24)
  header.writeUInt32LE(rate * 4, 28)
  header.writeUInt16LE(4, 32)
  header.writeUInt16LE(16, 34)
  header.write('data', 36)
  header.writeUInt32LE(pcm.length, 40)
  return Buffer.concat([header, pcm])
}

async function renderAudio(ctx, midi, format) {
  const { renderPCM } = require('./engine-synth.cjs')
  const { file, own } = await soundfont()
  const pcm = own ? await fluidsynth(ctx, midi, file) : await renderPCM(ctx, midi, file)
  if (format === 'wav') return wav(pcm)
  return ctx.run(['audio', 'mp3'], pcm, { max: maxAudio, timeout: audioTimeout })
}

// Another sound bank can use any feature of the SoundFont format. FluidSynth plays it, without
// its user startup files, and writes stereo, signed little-endian 16-bit samples.
async function fluidsynth({ cwd, run }, midi, font) {
  const synth = await executable('fluidsynth', 'ARIOLOS_FLUIDSYNTH_BIN')
  const input = path.join(cwd, 'score.mid')
  await fs.writeFile(input, midi, { mode: 0o600, flag: 'wx' })
  const config = path.join(cwd, 'fluid.conf')
  await fs.writeFile(config, '\n', { mode: 0o600, flag: 'wx' })
  return run(['-niq', '-f', config, '-F', '-', '-r', String(rate), '-T', 'raw', '-O', 's16', '-E', 'little',
    font, input], null, { max: maxAudio - 44, timeout: audioTimeout }, synth)
}

module.exports = { renderAudio }
