'use strict'

// Times Studio's own window on large scores, in the background and with a
// temporary profile. Your projects and settings stay untouched.
//   node bench/desktop.cjs [piano] [quartet] [orchestra] [score.ly ...] [--repeat 3] [--profile FILE]
const fs = require('node:fs/promises')
const os = require('node:os')
const path = require('node:path')
const { buildScore, sizes } = require('./scores.cjs')

process.env.NODE_TEST_CONTEXT ||= 'bench'
const { paths } = require('../start.cjs')
const { createProject } = require('../project.cjs')

// Runs in the page: note when a sound starts.
function listen() {
  window.bench = { sounds: [] }
  for (const type of [AudioBufferSourceNode, OscillatorNode]) {
    const start = type.prototype.start
    type.prototype.start = function (...args) {
      window.bench.sounds.push(performance.now())
      return start.apply(this, args)
    }
  }
}

async function run(name, source, repeat, profile) {
  const { electron, engine } = paths()
  const { _electron } = require('playwright-core')
  const root = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-bench-')))
  const rows = {}
  const keep = (label, ms) => { rows[label] = Math.min(rows[label] ?? Infinity, ms) }
  let app
  try {
    const folder = path.join(root, 'profile')
    await fs.mkdir(folder)
    const doc = await createProject(path.join(root, 'Bench'), source)
    app = await _electron.launch({ executablePath: electron,
      args: [path.resolve(__dirname, '..'), '--mute-audio'],
      env: { ...process.env, ARIOLOS_ENGINE: engine, ARIOLOS_STUDIO_PROFILE: folder } })
    const page = await app.firstWindow()
    page.setDefaultTimeout(30000)
    const errors = []
    page.on('pageerror', error => errors.push(error.message))
    await page.waitForLoadState()
    await page.evaluate(listen)
    await page.waitForFunction(() => !document.querySelector('#welcome').hidden)
    const client = await page.context().newCDPSession(page)

    const open = Date.now()
    await app.evaluate(({ app }, file) => { app.emit('open-file', { preventDefault() {} }, file) }, path.join(doc.directory, 'Project.ariolos'))
    await page.waitForFunction(() => document.querySelector('#status').dataset.state === 'ready')
    await page.waitForFunction(() => document.querySelector('#pages .paper > img')?.naturalWidth > 0)
    keep('open until visible', Date.now() - open)
    await page.locator('#editToggle').click()
    await page.locator('#pages .noteRing').waitFor()
    // Load the sound bank first. Later notes then show only the edit itself.
    await page.waitForTimeout(500)

    for (let i = 0; i < repeat; i++) {
      const last = i === repeat - 1 && profile
      if (last) {
        await client.send('Profiler.enable')
        await client.send('Profiler.setSamplingInterval', { interval: 500 })
        await client.send('Profiler.start')
      }
      const result = await page.evaluate(async key => {
        const pages = document.querySelector('#pages'), before = pages.querySelector('img').src
        window.bench.sounds.length = 0
        const busy = new PerformanceObserver(() => {})
        busy.observe({ type: 'longtask' })
        const started = performance.now()
        pages.dispatchEvent(new KeyboardEvent('keydown', { key, code: 'Key' + key.toUpperCase(), bubbles: true, cancelable: true }))
        const strip = document.querySelector('#editStrip')
        const wait = test => new Promise((resolve, reject) => {
          const limit = performance.now() + 15000;
          (function look() {
            if (test()) resolve()
            else if (performance.now() > limit) reject(new Error('No new page: ' + document.querySelector('#editFeedback')?.textContent + ' ' + test))
            else setTimeout(look, 4)
          })()
        })
        await wait(() => pages.querySelector('img') && pages.querySelector('img').src !== before)
        const shown = performance.now()
        const image = pages.querySelector('.noteRing')?.closest('.paper')?.querySelector('img') || pages.querySelector('img')
        await wait(() => image.naturalWidth)
        await image.decode()
        await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))
        const visible = performance.now()
        await wait(() => strip.getAttribute('aria-busy') !== 'true')
        const done = performance.now()
        const blocked = busy.takeRecords().reduce((sum, task) => sum + task.duration, 0)
        return { heard: window.bench.sounds[0] - started, replaced: shown - started, visible: visible - started, done: done - started, blocked }
      }, 'cdefgab'[i % 7])
      if (last) {
        const { profile: data } = await client.send('Profiler.stop')
        await fs.writeFile(profile, JSON.stringify(data))
      }
      keep('note heard', result.heard)
      keep('pages replaced', result.replaced)
      keep('note visible', result.visible)
      keep('next note possible', result.done)
      keep('window blocked', result.blocked)
    }
    for (const [label, action] of [
      ['scroll', "view.scrollTop += 400"], ['zoom', "view.dispatchEvent(new WheelEvent('wheel', { ctrlKey: true, deltaY: i < 20 ? -8 : 8, clientX: 600, clientY: 400, cancelable: true }))"]]) {
      const frames = await page.evaluate(async code => {
        const view = document.querySelector('#pages'), step = new Function('view', 'i', code), gaps = []
        view.scrollTop = 0
        let last = performance.now()
        for (let i = 0; i < 40; i++) {
          step(view, i)
          await new Promise(resolve => requestAnimationFrame(resolve))
          gaps.push(performance.now() - last)
          last = performance.now()
        }
        return gaps.sort((a, b) => a - b)
      }, action)
      keep(label + ' frame, median', frames[20])
      keep(label + ' frame, slowest', frames.at(-1))
    }
    if (errors.length) throw new Error(errors.join('\n'))
  } finally {
    await app?.close()
    await fs.rm(root, { recursive: true, force: true })
  }
  return { name, rows }
}

async function main(args) {
  const option = name => { const at = args.indexOf(name); return at < 0 ? undefined : args.splice(at, 2)[1] }
  const repeat = Number(option('--repeat') ?? 3), profile = option('--profile')
  for (const name of args.length ? args : Object.keys(sizes)) {
    const source = Object.hasOwn(sizes, name) ? buildScore(name) : await fs.readFile(name, 'utf8')
    const result = await run(path.basename(name), source, repeat, profile)
    console.log('\n' + result.name)
    for (const [label, ms] of Object.entries(result.rows)) console.log('  ' + label.padEnd(24) + ms.toFixed(0).padStart(8) + ' ms')
  }
}

main(process.argv.slice(2)).catch(error => { console.error(error); process.exitCode = 1 })
