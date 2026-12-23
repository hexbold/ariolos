'use strict';

const fs = require('node:fs');
const path = require('node:path');
const { spawn } = require('node:child_process');
const { once } = require('node:events');
const { setTimeout: delay } = require('node:timers/promises');
const { checkDesktopLaunch } = require('./desktop-mode.cjs');

// Use the Electron binary in node_modules. Requiring the electron package
// here could start a download on a machine without that binary.
function paths() {
  const dist = path.join(__dirname, 'node_modules/electron/dist');
  const runtime = process.platform === 'darwin' ? 'Electron.app/Contents/MacOS/Electron'
    : process.platform === 'win32' ? 'electron.exe' : 'electron';
  const contents = path.resolve(__dirname, '../../..');
  const mac = process.platform === 'darwin';
  const packaged = mac ? contents.endsWith('.app/Contents') && path.join(contents, 'Resources/app/studio') === __dirname
    : require('./package.json').release === true;
  const executable = !packaged ? path.join(dist, runtime)
    : mac ? path.join(contents, 'MacOS', require('../package.json').productName)
      : path.join(contents, process.platform === 'win32' ? 'Ariolos Studio.exe' : 'ariolos-studio');
  // The desktop app and the Studio CLI share one engine (engine-process.cjs).
  const file = process.platform === 'win32' ? 'ariolos.exe' : 'ariolos';
  const engine = process.env.ARIOLOS_ENGINE || path.join(__dirname, 'bin', file);
  if (!path.isAbsolute(engine)) throw new Error('ARIOLOS_ENGINE must be an absolute path.');
  for (const [file, hint] of [[executable, 'Run npm ci and npm run setup in studio/.'],
    [engine, 'Run npm run build:engine in studio/ or set ARIOLOS_ENGINE.']]) {
    try {
      if (!fs.statSync(file).isFile()) throw new Error();
      fs.accessSync(file, fs.constants.X_OK);
    } catch { throw new Error('Missing executable ' + file + '. ' + hint); }
  }
  // Packaging only needs paths on disk. Check GUI availability on launch.
  return { dist, packaged, executable, engine,
    get electron() { checkDesktopLaunch(); return executable; } };
}

function launch(project, detached = false) {
  const { electron, engine, packaged } = paths();
  const argv = packaged ? [] : [__dirname];
  if (project) {
    const input = path.resolve(project);
    // Chromium can reorder switches when notifying an existing Studio window.
    if (fs.statSync(input).isDirectory()) argv.push('--project-folder=' + input);
    else if (!/\.ariolos$/i.test(input)) throw new Error('Choose a folder or Project.ariolos. Use Import for .ly files.');
    else argv.push(input);
  }
  const env = { ...process.env, ARIOLOS_ENGINE: engine };
  delete env.ELECTRON_RUN_AS_NODE;
  return spawn(electron, argv, { cwd: __dirname, env, detached, stdio: detached ? 'ignore' : 'inherit' });
}

async function openStudio(project, start = launch) {
  const child = start(project, true);
  await once(child, 'spawn');
  // A Studio that cannot start ends at once. With a window already open the new
  // process hands the project over and ends with code 0.
  const timer = new AbortController();
  const [code, signal] = await Promise.race([
    once(child, 'exit'),
    delay(3000, [0], { signal: timer.signal }),
  ]);
  timer.abort();
  child.unref();
  if (code !== 0) {
    let help = '';
    try { help = require('./linux-sandbox.cjs').sandboxHelp(paths().executable); } catch { /* No runtime. */ }
    throw new Error('Studio could not start (' + (signal || 'exit code ' + code) + '). ' +
      (help || (require('./package.json').release ? '' : 'Run npm start in studio/ to see its messages.')));
  }
}

module.exports = { paths, launch, openStudio };
