'use strict'

// Keep project paths and project-controlled environment variables out of the
// command line. The selected engine and companion tools are trusted executables.
const { spawn } = require('node:child_process')
const { constants, promises: fs } = require('node:fs')
const os = require('node:os')
const path = require('node:path')

const MiB = 1024 * 1024
const windows = process.platform === 'win32'
const bin = path.resolve(__dirname, '../bin')
const system = windows
  ? [path.join(process.env.SystemRoot || 'C:\\Windows', 'System32')]
  : ['/opt/homebrew/bin', '/usr/local/bin', '/usr/bin', '/bin']

class EngineError extends Error {
  constructor(code, message, details) {
    super(message)
    this.name = 'EngineError'
    this.code = code
    if (details) this.details = details
  }
}

async function executable(name, setting, directories = [bin, ...system]) {
  const override = process.env[setting]
  if (override && !path.isAbsolute(override)) {
    throw new EngineError('invalid_path', setting + ' must be an absolute path.')
  }
  const file = windows ? name + '.exe' : name
  for (const candidate of override ? [override] : directories.map(dir => path.join(dir, file))) {
    try {
      if (!(await fs.stat(candidate)).isFile()) continue
      await fs.access(candidate, constants.X_OK)
      return candidate
    } catch (error) {
      if (!['ENOENT', 'EACCES', 'ENOTDIR'].includes(error.code)) throw error
    }
  }
  throw new EngineError('tool_missing', 'Cannot run ' + file + '. Check the installation or set ' + setting + ' to its absolute path.')
}

async function withEngine(signal, action) {
  signal?.throwIfAborted()
  const engine = await executable('ariolos', 'ARIOLOS_ENGINE', [path.join(__dirname, 'bin')])
  const cwd = await fs.mkdtemp(path.join(os.tmpdir(), 'ariolos-engine-'))
  // Calls that run side by side stop together once one of them settles the matter.
  const group = new AbortController()
  const either = signal ? AbortSignal.any([signal, group.signal]) : group.signal
  try {
    if (!windows) await fs.chmod(cwd, 0o700)
    const env = {
      HOME: cwd, TMPDIR: cwd, TEMP: cwd, TMP: cwd, LANG: 'en_US.UTF-8',
      PATH: [bin, ...system].join(path.delimiter),
    }
    if (windows) env.SystemRoot = process.env.SystemRoot || 'C:\\Windows'
    function run(args, input, { env: extra, max, timeout } = {}, program = engine) {
      return execute(program, args, input, { env: { ...env, ...extra }, cwd, signal: either, max, timeout })
    }
    return await action({ engine, cwd, run, signal, stop: reason => group.abort(reason) })
  } finally {
    await fs.rm(cwd, { force: true, recursive: true, maxRetries: 3 })
  }
}

function parseJSON(bytes) {
  try {
    return JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(bytes))
  } catch {
    throw new EngineError('engine_protocol', 'The Ariolos engine returned invalid JSON.')
  }
}

function failure(program, code, signal, stderr, output) {
  // LilyPond import refusals come as JSON on stdout even on nonzero exit.
  if (code === 3 && output[0] === 123) {
    const result = parseJSON(output)
    if (result?.refusals?.length) {
      const { line, code } = result.refusals[0]
      return new EngineError('import_refused', 'LilyPond import refused' + (line ? ' at line ' + line : '') + ' (' + code + ').', result)
    }
  }
  const text = stderr.toString('utf8').trim().slice(0, 2048)
  if (text.startsWith('unsupported_engrave: ')) {
    const issue = parseJSON(Buffer.from(text.slice('unsupported_engrave: '.length)))
    return new EngineError(issue.code, issue.message, issue)
  }
  const reason = /^([a-z][a-z0-9_]*)(?:[:\s]|$)/.exec(text)?.[1] || 'engine_failed'
  return new EngineError(reason, text || path.basename(program) + ' stopped (' + (signal || code) + ').')
}

function execute(program, args, input, { env, cwd, signal, max = 128 * MiB, timeout = 60_000 }) {
  signal?.throwIfAborted()
  if (args[0] === 'score') {
    env = { ...env, ARIOLOS_PARENT_WATCH: '1' }
    // On macOS the engine's worker applies only CPU and core limits. The CPU budget
    // covers all threads; the wall-clock timeout is separate.
    if (process.platform === 'darwin') env.ARIOLOS_WORKER_LIMITS = 'as=0\tcpu=' + Math.ceil(timeout / 500)
  }
  return new Promise((resolve, reject) => {
    const child = spawn(program, args, { env, cwd, windowsHide: true, detached: !windows, shell: false, stdio: 'pipe' })
    let stopped, length = 0, errorLength = 0
    const chunks = [], errors = []
    // Wait for close before cleaning up. On Unix also stop any dependent
    // executables in our group, without signalling the invoking application.
    function stop(error) {
      if (stopped) return
      stopped = error
      if (!child.pid) return
      if (!windows) {
        try { process.kill(-child.pid, 'SIGKILL'); return } catch { /* already exiting */ }
      }
      child.kill('SIGKILL')
    }
    const abort = () => stop(signal.reason)
    signal?.addEventListener('abort', abort, { once: true })
    const timer = setTimeout(() => stop(new EngineError('timeout', path.basename(program) + ' timed out.')), timeout)
    child.once('error', error => { stopped ??= error })
    child.stdout.on('error', stop)
    child.stderr.on('error', stop)
    child.stdout.on('data', data => {
      if (stopped) return
      length += data.length
      if (length > max) return stop(new EngineError('output_limit', 'Output exceeds the ' + Math.floor(max / MiB) + ' MiB limit.'))
      chunks.push(data)
    })
    child.stderr.on('data', data => {
      if (stopped) return
      errorLength += data.length
      if (errorLength > 64 * 1024) return stop(new EngineError('output_limit', 'Too many diagnostics from the engine.'))
      errors.push(data)
    })
    child.once('close', (code, sig) => {
      clearTimeout(timer)
      signal?.removeEventListener('abort', abort)
      if (stopped) return reject(stopped)
      try {
        const output = Buffer.concat(chunks, length)
        if (code !== 0) return reject(failure(program, code, sig, Buffer.concat(errors), output))
        if (!output.length) return reject(new EngineError('engine_protocol', path.basename(program) + ' returned no data.'))
        resolve(output)
      } catch (error) { reject(error) }
    })
    child.stdin.on('error', error => {
      // An early native refusal closes stdin. Keep the actual diagnostic.
      if (!['EPIPE', 'ECONNRESET', 'EOF'].includes(error.code)) stop(error)
    })
    child.stdin.end(input)
  })
}

module.exports = { MiB, EngineError, executable, parseJSON, withEngine }
