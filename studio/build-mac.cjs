'use strict';

// Local development bundle. No network, package installs or implicit Rust builds.
// The app for a public release is built by release/build.cjs, see release/README.md.
const fs = require('node:fs');
const path = require('node:path');
const { execFileSync } = require('node:child_process');
const { createHash } = require('node:crypto');
const { verify } = require('./native/build.cjs');
const { paths } = require('./start.cjs');
const { productName: studio, name, version } = require('./package.json');
const preview = require.main === module && process.argv[2] === '--preview';
const productName = preview ? studio + ' Preview' : studio;
const bundleId = 'com.ariolos.studio' + (preview ? '.preview' : '');
const markerType = bundleId + '.project';
const run = (binary, args, input) => execFileSync('/usr/bin/' + binary, args, { input, encoding: 'utf8' });

function rebrand(bundle, oldName, nextName, id, extra = {}) {
  const contents = path.join(bundle, 'Contents');
  const file = path.join(contents, 'Info.plist');
  const plist = JSON.parse(run('plutil', ['-convert', 'json', '-o', '-', file]));
  Object.assign(plist, {
    CFBundleExecutable: nextName, CFBundleName: nextName, CFBundleDisplayName: nextName,
    CFBundleIdentifier: id, CFBundleShortVersionString: version, CFBundleVersion: version,
  }, extra);
  delete plist.ElectronAsarIntegrity;
  run('plutil', ['-convert', 'xml1', '-o', file, '-'], JSON.stringify(plist));
  fs.renameSync(path.join(contents, 'MacOS', oldName), path.join(contents, 'MacOS', nextName));
}

function branding(bundle, image) {
  const contents = path.join(bundle, 'Contents');
  const fw = path.join(contents, 'Frameworks');
  for (const helper of fs.readdirSync(fw).filter(x => /^Electron Helper.*\.app$/.test(x))) {
    const next = helper.replace('Electron', productName);
    const suffix = helper.match(/\(([A-Za-z]+)\)/)?.[1];
    const id = bundleId + '.helper' + (suffix ? '.' + suffix.toLowerCase() : '');
    rebrand(path.join(fw, helper), path.basename(helper, '.app'), path.basename(next, '.app'), id);
    fs.renameSync(path.join(fw, helper), path.join(fw, next));
  }
  const icns = path.join(contents, 'Resources', 'electron.icns');
  if (Buffer.isBuffer(image)) {
    fs.writeFileSync(icns, image);
  } else if (process.env.ARIOLOS_ICON) {
    const icon = process.env.ARIOLOS_ICON;
    if (!path.isAbsolute(icon) || !icon.endsWith('.icns') || !fs.lstatSync(icon).isFile())
      throw new Error('ARIOLOS_ICON must name a local .icns file by absolute path.');
    fs.copyFileSync(icon, icns);
  } else if (fs.existsSync('/usr/bin/iconutil') && fs.existsSync('/usr/bin/sips')) {
    const icons = path.join(bundle, 'Ariolos.iconset');
    fs.mkdirSync(icons);
    for (const size of [16, 32, 128, 256, 512]) {
      for (const scale of [1, 2]) {
        const pixels = String(size * scale);
        const png = 'icon_' + size + 'x' + size + (scale === 2 ? '@2x' : '') + '.png';
        run('sips', ['-z', pixels, pixels, image, '--out', path.join(icons, png)]);
      }
    }
    run('iconutil', ['-c', 'icns', '-o', path.join(bundle, 'Ariolos.icns'), icons]);
    fs.renameSync(path.join(bundle, 'Ariolos.icns'), icns);
    fs.rmSync(icons, { recursive: true });
  }
  rebrand(bundle, 'Electron', productName, bundleId, {
    LSApplicationCategoryType: 'public.app-category.music',
    CFBundleDocumentTypes: preview ? [] : [{
      CFBundleTypeName: 'Ariolos project', CFBundleTypeRole: 'Editor',
      LSHandlerRank: 'Owner', LSItemContentTypes: [markerType],
      CFBundleTypeIconFile: 'electron.icns',
    }],
    UTExportedTypeDeclarations: preview ? [] : [{
      UTTypeIdentifier: markerType, UTTypeDescription: 'Ariolos project',
      UTTypeConformsTo: ['public.json'], UTTypeTagSpecification: { 'public.filename-extension': ['ariolos'] },
    }],
  });
}

// Keep project paths and personal files out of the application by copying just the runtime.
function inputs({engine, dist}) {
  const files = new Map();
  const add = (file, target) => {
    if (!fs.lstatSync(file).isFile()) throw new Error('Expected a regular file: ' + file);
    files.set(target, file);
  };
  const assets = path.join(__dirname, 'assets');
  const bank = path.join(assets, 'MuseScore_General_HQ.sf3');
  const source = file => add(path.join(__dirname, file), 'app/studio/' + file);
  for (const file of ['package.json', 'main.cjs', 'desktop-mode.cjs', 'preload.cjs', 'engine.cjs', 'engine-process.cjs',
    'engine-audio.cjs', 'engine-synth.cjs', 'engine-svg.cjs', 'project.cjs', 'templates.cjs', 'library.cjs', 'operations.cjs', 'session.cjs', 'archive.cjs',
    'ariolos', 'cli.cjs', 'launch.cjs', 'linux-sandbox.cjs', 'edit.cjs', 'rhythm.cjs', 'carry-input.cjs', 'voices.cjs', 'chord-heads.cjs', 'accidentals.cjs', 'tie-chain.cjs',
    'common-ties.cjs', 'tied-chords.cjs', 'tied-duration.cjs',
    'regroup-rests.cjs', 'respell.cjs', 'mark-placement.cjs', 'alternating.cjs', 'rest-visibility.cjs', 'chord-input.cjs', 'drum-edit.cjs',
    'dynamic-voices.cjs', 'written-part.cjs', 'written-edit.cjs', 'passage-paste.cjs', 'interval.cjs', 'transpose-bars.cjs', 'transpose-music.cjs', 'voice-transfer.cjs', 'regroup-tuplet.cjs', 'batch-marks.cjs', 'batch-pitches.cjs',
    'expressions.cjs', 'marking-preview.cjs', 'note-text.cjs', 'harmony.cjs', 'beams.cjs',
    'assembly.cjs', 'repeat-assemblies.cjs', 'clefs.cjs', 'tempo.cjs', 'key-change.cjs', 'meter-change.cjs',
    'rebar.cjs', 'rebar-score.cjs', 'divide-bar.cjs', 'staff-range.cjs', 'staff-voices.cjs', 'staff-changes.cjs', 'staff-chords.cjs', 'staff-marks.cjs', 'insert-input.cjs',
    'rehearsal.cjs', 'barlines.cjs', 'repeats.cjs', 'pickup.cjs',
    'ornament-notes.cjs',
    'playing-spans.cjs', 'hairpin-transition.cjs', 'dynamic-copy.cjs',
    'phrasing.cjs',
    'graces.cjs',
    'rest-input.cjs',
    'lyrics.cjs',
    'ensemble.cjs', 'ensemble-streams.cjs', 'append-bar.cjs', 'score-settings.cjs', 'templates/score.ly', 'templates/Project.ariolos', 'templates/AGENTS.md',
    'templates/ARIOLOS.md', 'renderer/index.html', 'renderer/style.css', 'renderer/app.js']) source(file);
  for (const file of ['studio.md', 'notation.md', 'editing.md']) add(path.join(__dirname, '../docs', file), 'app/docs/' + file);
  for (const file of fs.readdirSync(path.join(__dirname, 'renderer'))) {
    if (/^[a-z][a-z0-9-]*\.(js|css)$/.test(file)) source('renderer/' + file);
  }
  for (const file of fs.readdirSync(path.join(assets, 'fonts'))) {
    if (file === 'LICENSES.txt' || file.endsWith('.woff2')) {
      add(path.join(assets, 'fonts', file), 'app/studio/assets/fonts/' + file);
    }
  }
  add(path.join(assets, 'brand/favicon-192.png'), 'app/studio/assets/brand/favicon-192.png');
  add(path.join(dist, 'LICENSE'), 'LICENSE.electron.txt');
  add(path.join(dist, 'LICENSES.chromium.html'), 'LICENSES.chromium.html');
  // Keep the embedded fonts' terms and the native dependency notices with
  // the exact executable built for Studio, before applying the Mac signature.
  for (const file of verify(engine)) add(file, 'Licenses/' + path.basename(file));
  const notices = ['Bravura', 'Bravura-FONTLOG', 'Emmentaler', 'GUST-FONT-LICENSE',
    'LPPL-1.3c', 'TeX-Gyre-Schola', 'Unicode-3.0', 'Mantle', 'ReactiveObjC'];
  if (fs.existsSync(bank)) {
    if (createHash('sha256').update(fs.readFileSync(bank)).digest('hex') !==
        '59808788ee5d6e1b908f2b5ec717aba529c96973903c68139a35835f6db8d511')
      throw new Error('Review the new HQ SoundFont version and credits before packaging.');
    add(bank, 'app/studio/assets/MuseScore_General_HQ.sf3');
    notices.push('MuseScore_General_HQ', 'MuseScore_General_HQ-Debian');
  } else console.warn('HQ SoundFont unavailable. Playback will use the fallback synth.');
  for (const name of notices) add(path.join(__dirname, 'licenses', name + '.txt'), 'Licenses/' + name + '.txt');
  add(engine, 'app/studio/bin/ariolos');
  return files;
}

function assemble(target, dist, files) {
  run('ditto', ['--norsrc', '--noextattr', path.join(dist, 'Electron.app'), target]);
  const resources = path.join(target, 'Contents/Resources');
  fs.unlinkSync(path.join(resources, 'default_app.asar'));
  for (const [file, source] of files) {
    const dest = path.join(resources, file);
    fs.mkdirSync(path.dirname(dest), {recursive: true});
    fs.copyFileSync(source, dest, fs.constants.COPYFILE_EXCL);
  }
  fs.writeFileSync(path.join(resources, 'app/package.json'),
    JSON.stringify({name, productName, version, main: 'studio/main.cjs', preview}), {flag: 'wx'});
  // zsh's :A resolves any symlink to this launcher. Leave cwd and argv intact.
  fs.writeFileSync(path.join(resources, 'ariolos'), [
    '#!/bin/zsh -f', 'set -eu', 'resources=${0:A:h}', 'export ELECTRON_RUN_AS_NODE=1',
    'exec "$resources/../MacOS/' + productName + '" "$resources/app/studio/ariolos" "$@"', '',
  ].join('\n'), {flag: 'wx', mode: 0o755});
  branding(target, path.join(resources, 'app/studio/assets/brand/favicon-192.png'));
  const native = path.join(resources, 'app/studio/bin/ariolos');
  fs.chmodSync(native, 0o755);
  run('codesign', ['--force', '--sign', '-', native]);
  run('codesign', ['--force', '--deep', '--sign', '-', target]);
  run('codesign', ['--verify', '--deep', '--strict', target]);
}

function build(args) {
  const usage = 'Usage: node build-mac.cjs [--preview] "/absolute/path/Ariolos Studio.app" or --check';
  if (args[0] === '--help') return console.log(usage);
  const target = args[0];
  const check = target === '--check';
  if (args.length !== 1 || (!check && (!path.isAbsolute(target) || path.extname(target) !== '.app')))
    throw new Error(usage);
  if (process.platform !== 'darwin') throw new Error('Build this bundle on macOS.');
  const config = paths();
  if (!check && fs.lstatSync(target, {throwIfNoEntry:false})) throw new Error('Destination already exists: ' + target);
  const files = inputs(config);
  if (check) return console.log('Verified ' + files.size + ' local input files and Electron.');
  const {bavail, bsize} = fs.statfsSync(path.dirname(target));
  if (bavail * bsize < 2 * 1024 ** 3) throw new Error('Keep at least 2 GiB free before packaging.');
  fs.mkdirSync(target);
  const created = fs.lstatSync(target);
  try {
    assemble(target, config.dist, files);
  } catch (error) {
    const current = fs.lstatSync(target, {throwIfNoEntry:false});
    if (current?.ino === created.ino && current.dev === created.dev) fs.rmSync(target, {recursive:true});
    throw error;
  }
  console.log('Created ' + target + '\nCLI: ' + path.join(target, 'Contents/Resources/ariolos'));
}

if (require.main === module) {
  try { build(process.argv.slice(preview ? 3 : 2)); }
  catch (error) { console.error(error.message); process.exitCode = 1; }
}
module.exports = { branding };
