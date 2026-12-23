'use strict'

const fs = require('node:fs')
const os = require('node:os')
const path = require('node:path')
const { createHash } = require('node:crypto')
const { execFileSync } = require('node:child_process')
const root = path.resolve(__dirname, '../..')
const cli = 'ariolos-studio-cli'
const binary = process.platform === 'win32' ? 'ariolos.exe' : 'ariolos'
const fonts = ['regular', 'bold', 'italic', 'bolditalic'].map(face => 'texgyreschola-' + face + '.otf')
const notices = ['Rust.txt', 'Rust-library.html', ...fonts]
const read = file => fs.readFileSync(file, 'utf8')
const hash = data => createHash('sha256').update(data).digest('hex')

// One hash over this script and the locked dependency versions.
function recipe() {
  return hash(JSON.stringify([__filename, path.join(root, 'Cargo.lock')].map(file => hash(fs.readFileSync(file)))))
}

// Package only a binary and notices that one build made with the current
// script and Cargo.lock.
function verify(engine) {
  const file = name => path.join(path.dirname(engine), name)
  const receipt = JSON.parse(read(file('engine.json')))
  if (receipt.recipe !== recipe() || [binary, ...notices].some(name =>
    receipt.files[name] !== hash(fs.readFileSync(name === binary ? engine : file(name)))))
    throw Error('Stale Studio engine or notices. Run npm run build:engine again.')
  return notices.map(file)
}

function writeNotices(dest, get, packages) {
  const lines = get('cargo', ['tree', '--frozen', '-p', cli, '--prefix', 'none', '--edges', 'normal,build'])
  const ids = new Set(lines.trim().split(/\r?\n/).map(line => line.split(' ').slice(0, 2).join(' ')))
  const texts = ['Ariolos Studio native engine', get('rustc', ['--version']).trim(),
    'Runtime and build dependencies. For dual-licensed packages the included license applies.']
  for (const id of [...ids].sort()) {
    const pkg = packages.find(p => p.name + ' v' + p.version === id)
    if (!pkg) throw Error('Unresolved package ' + id)
    if (!pkg.source && pkg.name.startsWith('ariolos-')) continue
    const base = path.dirname(pkg.manifest_path)
    const files = fs.readdirSync(base).filter(s => /^(LICENSE(-(MIT|BOOST|UNICODE)(\.md)?|-libm\.txt)?|NOTICE)$/.test(s)).sort()
    if (!files.some(f => /^LICENSE(-(MIT|BOOST)|$)/.test(f)) ||
        (pkg.license.includes('Unicode') && !files.includes('LICENSE-UNICODE')) ||
        (pkg.name === 'subsetter' && !files.includes('NOTICE')) ||
        (pkg.name === 'rusty_mp3' && !files.includes('LICENSE-libm.txt')))
      throw Error('Review notices for ' + id)
    texts.push(id + '\n' + (pkg.repository || 'https://crates.io/crates/' + pkg.name))
    for (const file of files) texts.push(read(path.join(base, file)))
  }
  fs.writeFileSync(path.join(dest, 'Rust.txt'), texts.join('\n\n'))
  for (const name of fonts) fs.copyFileSync(path.join(root, 'crates/ariolos-engrave/fonts/texgyre-schola', name),
    path.join(dest, name))
}

function build() {
  const revision = recipe()
  const dest = path.resolve(__dirname, '../bin')
  // Keep the entire remap flag together when the home directory contains spaces.
  const flags = ['--remap-path-prefix=' + os.homedir() + '=/developer']
  // On Windows the engine carries its C runtime, and the name of its symbol file without a folder.
  if (process.platform === 'win32') flags.push('-Ctarget-feature=+crt-static', '-Clink-arg=/PDBALTPATH:%_PDB%')
  const env = { ...process.env, CARGO_INCREMENTAL: '0', CARGO_ENCODED_RUSTFLAGS: flags.join('\x1f') }
  const get = (program, args) => execFileSync(program, args, { cwd: root, env, encoding: 'utf8', maxBuffer: 8 << 20 })
  const library = path.join(get('rustc', ['--print', 'sysroot']).trim(), 'share/doc/rust/COPYRIGHT-library.html')
  if (!fs.existsSync(library))
    throw Error('Missing ' + library + '. The rustc component of a rustup toolchain installs this notice.')
  fs.mkdirSync(dest, { recursive: true })
  const pending = fs.mkdtempSync(path.join(dest, '.build-'))
  try {
    execFileSync('cargo', ['build', '--release', '--locked', '-p', cli], { cwd: root, env, stdio: 'inherit' })
    const host = get('rustc', ['-vV']).match(/^host: (.+)$/m)[1]
    const metadata = JSON.parse(get('cargo', ['metadata', '--locked', '--format-version', '1',
      '--filter-platform', host]))
    writeNotices(pending, get, metadata.packages)
    fs.copyFileSync(library, path.join(pending, 'Rust-library.html'))
    const engine = path.join(pending, binary)
    fs.copyFileSync(path.join(metadata.target_directory, 'release', binary), engine)
    const files = Object.fromEntries([binary, ...notices].map(name => [name, hash(fs.readFileSync(path.join(pending, name)))]))
    fs.writeFileSync(path.join(pending, 'engine.json'), JSON.stringify({ recipe: revision, files }))
    verify(engine)
    for (const name of [...notices, binary, 'engine.json']) fs.renameSync(path.join(pending, name), path.join(dest, name))
    console.log('Built ' + path.join(dest, binary))
  } finally {
    fs.rmSync(pending, { recursive: true, force: true })
  }
}
if (require.main === module) build()
module.exports = { verify }
