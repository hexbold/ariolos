'use strict'

// Ubuntu 24.04 and later let only programs with an AppArmor profile create the
// namespaces that Chromium's sandbox needs. Without one Electron stops at start.
// Setup writes the profile. Only the user can install it, because that needs sudo.
const fs = require('node:fs')
const path = require('node:path')
// The installed app and a source folder have a profile each: one names one program.
const name = require('./package.json').release ? 'ariolos-studio-app' : 'ariolos-studio'
const installed = '/etc/apparmor.d/' + name

function profile(executable) {
  if (/["\r\n]/.test(executable)) throw Error('The Studio folder needs a path without quotes and line breaks.')
  const pattern = executable.replace(/[\\*?[\]{}]/g, '\\$&')
  return ['# Lets Ariolos Studio use the sandbox of its Electron runtime.',
    'abi <abi/4.0>,', 'include <tunables/global>', '',
    'profile ' + name + ' "' + pattern + '" flags=(unconfined) {', '  userns,', '}', ''].join('\n')
}

function read(file) {
  try { return fs.readFileSync(file, 'utf8') } catch { return '' }
}

// The commands to run, or null on a system that needs none.
function sandboxHelp(executable, { platform = process.platform, readFile = read, folder = path.join(__dirname, 'bin') } = {}) {
  if (platform !== 'linux' ||
      readFile('/proc/sys/kernel/apparmor_restrict_unprivileged_userns').trim() !== '1') return null
  const text = profile(executable)
  if (readFile(installed) === text) return null
  const file = path.join(folder, 'ariolos-studio.apparmor')
  fs.mkdirSync(folder, { recursive: true })
  fs.writeFileSync(file, text)
  const quote = value => "'" + value.replaceAll("'", "'\\''") + "'"
  return ['This Linux system blocks the sandbox of Studio. Run these commands once, and again if you move the folder:',
    '  sudo cp ' + quote(file) + ' ' + installed,
    '  sudo apparmor_parser -r ' + installed].join('\n')
}

// The install script runs this file with the installed program as its argument.
if (require.main === module) {
  const help = sandboxHelp(process.argv[2])
  if (help) console.log(help)
}

module.exports = { profile, sandboxHelp }
