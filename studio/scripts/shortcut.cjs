'use strict'

// Install per user. Shortcuts point to the local runtime and checkout, so no
// terminal, global npm prefix or shell startup files are needed to open Studio.
const { execFileSync } = require('node:child_process')
const fs = require('node:fs')
const os = require('node:os')
const path = require('node:path')
const { paths } = require('../launch.cjs')
const { productName } = require('../package.json')
const root = path.resolve(__dirname, '..')
const icon = path.join(root, 'assets/brand/favicon-192.png')

function macApp(file, executable) {
  fs.mkdirSync(file)
  try {
    const contents = path.join(file, 'Contents')
    fs.mkdirSync(path.join(contents, 'MacOS'), { recursive: true })
    fs.mkdirSync(path.join(contents, 'Resources'))
    const quote = value => "'" + value.replaceAll("'", "'\\''") + "'"
    const script = ['#!/bin/sh', 'unset ELECTRON_RUN_AS_NODE', 'exec ' + quote(executable) + ' ' + quote(root), '']
    fs.writeFileSync(path.join(contents, 'MacOS/launch'), script.join('\n'), { mode: 0o755 })
    execFileSync('/usr/bin/sips', ['-z', '256', '256', '-s', 'format', 'icns', icon,
      '--out', path.join(contents, 'Resources/Studio.icns')], { stdio: 'pipe' })
    execFileSync('/usr/bin/plutil', ['-convert', 'xml1', '-o', path.join(contents, 'Info.plist'), '-'], {
      input: JSON.stringify({
        CFBundlePackageType: 'APPL', CFBundleName: productName,
        CFBundleIdentifier: 'com.ariolos.studio.launcher',
        CFBundleExecutable: 'launch', CFBundleIconFile: 'Studio.icns',
      }),
    })
  } catch (error) {
    fs.rmSync(file, { recursive: true, force: true })
    throw error
  }
}

function powershell(command, values = {}) {
  const exe = path.join(process.env.SystemRoot, 'System32/WindowsPowerShell/v1.0/powershell.exe')
  const prelude = "$ErrorActionPreference='Stop'; [Console]::OutputEncoding=[Text.UTF8Encoding]::new($false); "
  return execFileSync(exe, ['-NoProfile', '-NonInteractive', '-Command', prelude + command],
    { encoding: 'utf8', env: windowsEnv(values), timeout: 15000 }).trimEnd()
}

// Started from PowerShell 7, Windows PowerShell would look for its commands in
// the modules of version 7 and not find them.
function windowsEnv(values = {}) {
  const env = Object.entries(process.env).filter(([name]) => name.toLowerCase() !== 'psmodulepath')
  return { ...Object.fromEntries(env), ...values }
}

function windowsLink(file, executable) {
  // A single PNG image inside a Windows icon directory.
  const ico = path.join(root, 'bin/ariolos.ico')
  const image = fs.readFileSync(icon)
  const header = Buffer.from('000001000100c0c00000010020000000000016000000', 'hex')
  header.writeUInt32LE(image.length, 14)
  if (!fs.existsSync(ico)) fs.writeFileSync(ico, Buffer.concat([header, image]), { flag: 'wx' })
  const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'ariolos-link-'))
  try {
    const link = path.join(temp, 'Studio.lnk')
    // Pass paths as data. WScript.Save would replace an existing link.
    powershell([
      '$shell = New-Object -ComObject WScript.Shell',
      '$link = $shell.CreateShortcut($env:STUDIO_LINK)',
      '$link.TargetPath = $env:STUDIO_EXE',
      '$link.Arguments = [string][char]34 + $env:STUDIO_ROOT + [char]34',
      '$link.WorkingDirectory = $env:STUDIO_ROOT',
      '$link.IconLocation = $env:STUDIO_ICON + ",0"',
      '$link.Save()',
    ].join('; '), { STUDIO_LINK: link, STUDIO_EXE: executable, STUDIO_ROOT: root, STUDIO_ICON: ico })
    fs.copyFileSync(link, file, fs.constants.COPYFILE_EXCL)
  } finally {
    fs.rmSync(temp, { recursive: true, force: true })
  }
}

function desktopEntry(executable, folder = root, image = icon) {
  // Desktop Entry string escaping is applied after quoting each Exec argument.
  if ([executable, folder, image].some(value => /[\r\n]/.test(value)))
    throw Error('A desktop shortcut needs a path without line breaks.')
  const escape = value => value.replaceAll('\\', '\\\\').replaceAll('\t', '\\t')
  const arg = value => '"' + escape(value.replace(/["$\x60\\]/g, '\\$&').replaceAll('%', '%%')) + '"'
  return ['[Desktop Entry]', 'Type=Application', 'Name=' + productName,
    'Exec=' + arg(executable) + ' ' + arg(folder), 'Icon=' + escape(image),
    'Terminal=false', 'Categories=AudioVideo;Music;', ''].join('\n')
}

function desktopFolder(home) {
  if (process.platform === 'win32') return powershell("[Environment]::GetFolderPath('DesktopDirectory')")
  if (process.platform === 'linux') {
    try {
      const dir = execFileSync('xdg-user-dir', ['DESKTOP'], { encoding: 'utf8', timeout: 3000 }).trimEnd()
      if (path.isAbsolute(dir)) return path.resolve(dir) === home ? null : dir
    } catch { /* Use the conventional location if xdg-user-dir is unavailable. */ }
  }
  return path.join(home, 'Desktop')
}

function install(executable, { platform = process.platform, home = os.homedir(),
  desktop = desktopFolder(home), data = process.env.XDG_DATA_HOME } = {}) {
  function create(file, write) {
    try {
      write(file, executable)
      console.log('Created ' + file)
    } catch (error) {
      if (error.code !== 'EEXIST') throw error
      console.log('Kept existing ' + file)
    }
  }
  if (platform === 'linux') {
    const applications = path.join(data && path.isAbsolute(data) ? data : path.join(home, '.local/share'), 'applications')
    fs.mkdirSync(applications, { recursive: true })
    const entry = desktopEntry(executable)
    const write = file => fs.writeFileSync(file, entry, { flag: 'wx', mode: 0o755 })
    create(path.join(applications, 'com.ariolos.studio.desktop'), write)
    if (desktop && fs.existsSync(desktop)) create(path.join(desktop, productName + '.desktop'), write)
  } else {
    if (!desktop || !path.isAbsolute(desktop)) throw Error('No desktop folder found.')
    if (platform === 'darwin') create(path.join(desktop, productName + '.app'), macApp)
    else if (platform === 'win32') create(path.join(desktop, productName + '.lnk'), windowsLink)
    else throw Error('Unsupported desktop: ' + platform)
  }
}

if (require.main === module) {
  try {
    install(paths().executable)
  } catch (error) {
    console.warn('Could not create the Studio shortcut. ' + error.message)
    console.warn('Run npm run shortcut to retry, or use npm start from the studio folder.')
    // A read-only desktop must not prevent a working CLI and Studio setup.
    if (process.env.npm_lifecycle_event !== 'setup') process.exitCode = 1
  }
  try {
    const help = require('../linux-sandbox.cjs').sandboxHelp(paths().executable)
    if (help) console.warn('\n' + help)
  } catch (error) { console.warn(error.message) }
}

module.exports = { install, desktopEntry, windowsEnv }
