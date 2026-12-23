'use strict';

const fs = require('node:fs/promises');
const { constants: C } = require('node:fs');
const path = require('node:path');
const { createHash, randomUUID } = require('node:crypto');
const { isUtf8 } = require('node:buffer');
const { setTimeout: delay } = require('node:timers/promises');
const { writeZip } = require('./archive.cjs');

const SCORE = 'score.ly';
const MARKER = 'Project.ariolos';
const DOCS = ['ARIOLOS.md', 'AGENTS.md'];
const HISTORY = '.ariolos/history';
const SOURCE_LIMIT = 4 * 1024 ** 2;
const AUDIO_LIMIT = 128 * 1024 ** 2;
const ASSET_DIRS = ['exports', 'performances'];
const OUTPUT = /\.(?:pdf|svg|mid|midi|musicxml|mxl|mscz|wav|mp3)$/i;
// Linear histories keep their original names. At a fork identify the
// exact predecessor, even if several earlier scores had identical music.
const HISTORY_ID = /^(\d{4}-\d\d-\d\dT\d\d-\d\d-\d\d\.\d{3}Z)-(?:from-([a-f0-9]{64})-)?([a-f0-9]{64})\.ly$/;
const digest = data => createHash('sha256').update(data).digest('hex');
const template = name => fs.readFile(path.join(__dirname, 'templates', name));
const same = (a, b) => a.dev === b.dev && a.ino === b.ino;

function check(condition, message) {
  if (!condition) throw new Error(message);
}

function safeName(name) {
  return typeof name === 'string' && name.isWellFormed() && name.length > 0 && name !== '.' && name !== '..'
    && !/[<>:"/\\|?*\x00-\x1f\x7f]|[. ]$/.test(name)
    && !/^(?:con|prn|aux|nul|com[1-9]|lpt[1-9])(?:\.|$)/i.test(name)
    && Buffer.byteLength(name) <= 255;
}

function sourceBytes(source) {
  check(typeof source === 'string' && source.isWellFormed() && !source.includes('\0'), 'Expected UTF-8 score text.');
  check(Buffer.byteLength(source) <= SOURCE_LIMIT, 'The score exceeds 4 MiB.');
  return Buffer.from(source);
}

async function stat(file) {
  try { return await fs.lstat(file); }
  catch (error) { if (error.code !== 'ENOENT') throw error; }
}

async function folderIdentity(dir) {
  const info = await fs.lstat(dir, { bigint: true });
  check(info.isDirectory(), 'Project folder unavailable.');
  return info.dev + '/' + info.ino;
}

// Verify every component before using a path supplied by a project. No recursive
// mkdir or traversal through project symlinks. macOS exposes /tmp and /var as aliases.
async function directory(dir) {
  const full = path.resolve(dir);
  const root = path.parse(full).root;
  let parent = root;
  for (const part of full.slice(root.length).split(path.sep).filter(Boolean)) {
    const child = path.join(parent, part);
    if (process.platform === 'darwin' && ['/var', '/tmp', '/etc'].includes(child)) {
      parent = await fs.realpath(child);
    } else {
      check((await fs.lstat(child)).isDirectory(), 'Expected a directory without links at ' + child);
      parent = child;
    }
  }
  return fs.realpath(parent);
}

async function subdir(root, relative, create = false) {
  let current = root;
  for (const name of relative.split('/')) {
    check(safeName(name), 'Invalid folder name.');
    current = path.join(current, name);
    if (create) {
      try { await fs.mkdir(current, { mode: 0o700 }); }
      catch (error) { if (error.code !== 'EEXIST') throw error; }
    }
    const s = await stat(current);
    if (!s) return undefined;
    check(s.isDirectory(), 'Expected a directory without links at ' + current);
  }
  return current;
}

function regular(s, file) {
  check(s?.isFile() && s.nlink === 1, 'Expected a regular file without links at ' + file);
}

// Read only from a checked handle. The extra byte detects growth during the read.
async function readFile(file, limit) {
  const dir = await directory(path.dirname(file));
  const before = await fs.lstat(file);
  regular(before, file);
  check(before.size <= limit, path.basename(file) + ' exceeds ' + (limit / 1024 ** 2) + ' MiB.');
  const handle = await fs.open(file, C.O_RDONLY | (C.O_NOFOLLOW || 0) | (C.O_NONBLOCK || 0));
  const changed = 'File changed during reading. Please retry.';
  try {
    const opened = await handle.stat();
    check(same(before, opened) && opened.size === before.size, changed);
    const bytes = Buffer.allocUnsafe(before.size + 1);
    let offset = 0;
    while (offset < bytes.length) {
      const { bytesRead } = await handle.read(bytes, offset, bytes.length - offset, offset);
      if (!bytesRead) break;
      offset += bytesRead;
    }
    const after = await fs.lstat(file);
    check(same(opened, after) && offset === opened.size && after.size === opened.size
      && after.mtimeMs === opened.mtimeMs && after.ctimeMs === opened.ctimeMs
      && dir === await fs.realpath(path.dirname(file)), changed);
    return bytes.subarray(0, offset);
  } finally { await handle.close(); }
}

function decode(bytes) {
  check(isUtf8(bytes) && !bytes.includes(0), 'Expected a UTF-8 text file without NUL characters.');
  return bytes.toString('utf8');
}

async function readScore(input) {
  const selected = path.resolve(input);
  const info = await fs.lstat(selected);
  const dir = await directory(info.isDirectory() ? selected : path.dirname(selected));
  let name = info.isDirectory() ? SCORE : path.basename(selected);
  if (name === MARKER) {
    const bytes = await readFile(path.join(dir, name), 4096);
    let marker;
    try { marker = JSON.parse(decode(bytes)); } catch {}
    check(marker?.format === 'ariolos-project' && marker.version === 1, 'Unsupported Project.ariolos marker.');
    name = SCORE;
  }
  check(/\.ly$/i.test(name), 'Open a project folder, Project.ariolos or a .ly score.');
  const file = path.join(dir, name);
  const bytes = await readFile(file, SOURCE_LIMIT);
  return { source: decode(bytes), path: file, directory: dir, project: name === SCORE, hash: digest(bytes) };
}

// Never replace a file or symlink. Only remove the exact inode we created on failure.
async function unlinkOwned(file, owned) {
  if (!owned) return;
  await directory(path.dirname(file));
  const current = await stat(file);
  if (current && same(current, owned)) await fs.unlink(file);
}

async function exclusive(file, write) {
  const parent = await directory(path.dirname(file));
  const handle = await fs.open(file, 'wx', 0o600);
  let owned;
  try {
    try {
      owned = await handle.stat();
      check(parent === await fs.realpath(path.dirname(file)), 'Destination folder changed.');
      await write(handle);
      await handle.sync();
    } finally { await handle.close(); }
    return owned;
  } catch (error) {
    await unlinkOwned(file, owned).catch(() => {});
    throw error;
  }
}

// Windows refuses to replace a file while another program, such as a virus
// scanner, has it open. Try again for about a second.
async function replace(temp, file, verify) {
  for (let wait = 20; ; wait *= 2) {
    try { return await fs.rename(temp, file); }
    catch (error) {
      if (process.platform !== 'win32' || wait > 640 || !['EPERM', 'EACCES', 'EBUSY'].includes(error.code)) throw error;
    }
    await delay(wait);
    await verify();
  }
}

// Publish complete files with an atomic no-replace link where available.
// FAT volumes fall back to exclusive creation, still never replacing a file.
// Windows reports a volume without links as EISDIR.
async function publish(file, write) {
  const parent = await directory(path.dirname(file));
  const name = path.basename(file);
  check(safeName(name), 'Use a single portable filename.');
  const target = path.join(parent, name);
  if (await stat(target)) {
    throw Object.assign(new Error('File already exists. Choose a new name: ' + target), { code: 'EEXIST' });
  }
  const temp = path.join(parent, '.ariolos-' + randomUUID() + '.tmp');
  const owned = await exclusive(temp, write);
  try {
    check(parent === await directory(parent) && same(owned, await fs.lstat(temp)), 'Destination changed.');
    try { await fs.link(temp, target); }
    catch (error) {
      if (!['EPERM', 'ENOSYS', 'ENOTSUP', 'EOPNOTSUPP', 'EISDIR'].includes(error.code)) throw error;
      return await exclusive(target, write);
    }
    return owned;
  } finally { await unlinkOwned(temp, owned); }
}

async function writeNew(destination, bytes) {
  const file = path.resolve(destination);
  check(typeof bytes === 'string' || bytes instanceof Uint8Array, 'Expected text or binary output.');
  await publish(file, h => h.writeFile(bytes));
  return file;
}

async function numbered(dir, name, write) {
  check(safeName(name), 'Use a single portable filename.');
  const { name: stem, ext } = path.parse(name);
  for (let n = 1; n <= 10000; n++) {
    const file = path.join(dir, n === 1 ? name : stem + ' (' + n + ')' + ext);
    try { await publish(file, write); return file; }
    catch (error) { if (error.code !== 'EEXIST') throw error; }
  }
  throw new Error('Choose a different filename.');
}

async function createProject(dir, source) {
  const full = path.resolve(dir);
  const name = path.basename(full);
  check(safeName(name), 'Choose a portable project folder name.');
  const target = path.join(await directory(path.dirname(full)), name);
  const files = await Promise.all([MARKER, ...DOCS].map(async n => [n, await template(n)]));
  const score = source === undefined ? await template(SCORE) : sourceBytes(source);
  // mkdir exclusively claims the name. An ordinary directory rename could
  // silently replace another user's empty folder. Publish score.ly last.
  await fs.mkdir(target, { mode: 0o700 });
  const created = [];
  const folders = [];
  try {
    for (const part of [...ASSET_DIRS, '.ariolos', HISTORY]) {
      const folder = path.join(target, part);
      await directory(path.dirname(folder));
      await fs.mkdir(folder, { mode: 0o700 });
      folders.push(folder);
    }
    for (const [filename, data] of [...files, [SCORE, score]]) {
      const file = path.join(target, filename);
      created.push([file, await publish(file, h => h.writeFile(data))]);
    }
    return await readScore(target);
  } catch (error) {
    for (const [file, inode] of created.reverse()) await unlinkOwned(file, inode).catch(() => {});
    for (const folder of [...folders.reverse(), target]) await fs.rmdir(folder).catch(() => {});
    throw error;
  }
}

async function restoreDocs(dir) {
  const root = await directory(dir);
  const restored = [];
  for (const name of DOCS) {
    const file = path.join(root, name);
    const info = await stat(file);
    if (info) { regular(info, file); continue; }
    const bytes = await template(name);
    await writeNew(file, bytes);
    restored.push(name);
  }
  return restored;
}

function historyInfo(id) {
  const match = typeof id === 'string' && HISTORY_ID.exec(id);
  if (!match) return;
  const time = match[1].replace(/T(\d\d)-(\d\d)-/, 'T$1:$2:');
  if (Number.isFinite(Date.parse(time)) && new Date(time).toISOString() === time) return { id, time };
}

async function listHistory(dir) {
  const folder = await subdir(await directory(dir), HISTORY);
  if (!folder) return [];
  const entries = [];
  let count = 0;
  for await (const entry of await fs.opendir(folder)) {
    check(++count <= 4096, 'The history folder has too many entries.');
    const item = entry.isFile() && historyInfo(entry.name);
    if (!item) continue;
    const s = await stat(path.join(folder, item.id));
    if (s?.isFile() && s.nlink === 1 && s.size <= SOURCE_LIMIT) entries.push(item);
  }
  return entries.sort((a, b) => b.id.localeCompare(a.id));
}

function historySteps(history, index, preferred) {
  const current = history[index].id;
  const older = new Map();
  let previous = null, next = null;
  // Only link to older versions. An expired or missing branch root ends
  // the trail rather than taking the user through the abandoned changes.
  for (let i = history.length - 1; i >= 0; i--) {
    const id = history[i].id;
    const from = HISTORY_ID.exec(id)[2];
    const parent = from ? older.get(from) : history[i + 1]?.id;
    if (id === current) previous = parent ?? null;
    if (parent === current && next !== preferred) next = id;
    older.set(digest(id), id);
  }
  return { previous, next };
}

async function readSnapshot(dir, id) {
  check(historyInfo(id), 'Invalid snapshot ID.');
  const folder = await subdir(await directory(dir), HISTORY);
  check(folder, 'This snapshot is no longer available.');
  const bytes = await readFile(path.join(folder, id), SOURCE_LIMIT);
  if (digest(bytes) !== HISTORY_ID.exec(id)[3]) {
    throw Object.assign(new Error('This snapshot was edited outside Ariolos.'), { code: 'EDITED_SNAPSHOT' });
  }
  return decode(bytes);
}

async function removeSnapshots(dir, items) {
  let count = 0;
  for (const { id } of items) {
    const file = path.join(dir, HISTORY, id);
    const before = await stat(file);
    if (!before) continue;
    if (!before.isFile() || before.nlink !== 1) continue;
    try {
      const bytes = await readFile(file, SOURCE_LIMIT);
      if (digest(bytes) !== HISTORY_ID.exec(id)[3]) continue;
      await unlinkOwned(file, before);
      count++;
    } catch (error) { if (error.code !== 'ENOENT') throw error; }
  }
  return count;
}

// A watcher can report several events for one save. Serialize only local history
// maintenance. External score writers are independent and never locked.
const historyWrites = new Map();
async function historyWrite(dir, callback) {
  const root = await directory(dir);
  const next = (historyWrites.get(root) || Promise.resolve()).catch(() => {}).then(() => callback(root));
  historyWrites.set(root, next);
  try { return await next; }
  finally { if (historyWrites.get(root) === next) historyWrites.delete(root); }
}

async function saveSnapshot(dir, source, cursor = null) {
  return historyWrite(dir, root => appendSnapshot(root, source, cursor));
}

// Called inside historyWrite. During a score replacement, keep the existing history
// and track added files until the working score is published.
async function appendSnapshot(root, source, cursor, pending, parent) {
  const bytes = sourceBytes(source);
  const hash = digest(bytes);
  const folder = await subdir(root, HISTORY, true);
  const entries = await listHistory(root);
  const latest = entries[0];
  const branch = parent && parent !== latest?.id;
  // Rescanning a restored version should leave its redo entries intact.
  // Compare IDs too, since A -> B -> A has two distinct positions for A.
  const selected = entries.find(entry => entry.id === cursor);
  for (const position of branch ? [] : new Set([selected, latest])) {
    if (!position?.id.endsWith('-' + hash + '.ly')) continue;
    try { if (await readSnapshot(root, position.id) === source) return position; }
    // If that snapshot is missing or edited by hand, keep the user's changes
    // and save the current score under a fresh id.
    catch (error) { if (!['ENOENT', 'EDITED_SNAPSHOT'].includes(error.code)) throw error; }
  }
  const ms = Math.max(Date.now(), latest ? Date.parse(latest.time) + 1 : 0);
  const time = new Date(ms).toISOString();
  const link = branch ? 'from-' + digest(parent) + '-' : '';
  const id = time.replaceAll(':', '-') + '-' + link + hash + '.ly';
  const file = path.join(folder, id);
  const owned = await publish(file, handle => handle.writeFile(bytes));
  if (pending) pending.push({ file, owned, id });
  else await removeSnapshots(root, entries.slice(49));
  return { id, time };
}

async function restoreCopy(dir, id) {
  const root = await directory(dir);
  const source = await readSnapshot(root, id);
  return numbered(root, 'Restored ' + id.slice(0, 19).replace('T', ' ') + '.ly', h => h.writeFile(source));
}

async function restoreSnapshot(dir, id, source, expected) {
  return (await replaceScore(dir, source, expected, { id })).hash;
}

async function commitEdit(dir, before, source, expected) {
  return replaceScore(dir, source, expected, { before });
}

// Only an explicit edit or restore may replace score.ly. The caller preflights
// this exact target with the gate and engraver. Keep both versions verifiable
// throughout replacement and serialize with local snapshot deletion.
async function replaceScore(dir, source, expected, request) {
  const bytes = sourceBytes(source);
  const hash = digest(bytes);
  return historyWrite(dir, async root => {
    const file = path.join(root, SCORE);
    const changed = 'The score changed. Please refresh before saving.';
    const edit = Object.hasOwn(request, 'before');
    let { id } = request;
    let current = expected.current;
    const verify = async () => {
      check(await folderIdentity(root) === expected.root, 'The folder changed. Please reopen it.');
      const state = await fs.lstat(file, { bigint: true });
      check(state.isFile() && state.nlink === 1n && same(state, expected.file)
        && state.ctimeNs === expected.file.ctimeNs && state.mtimeNs === expected.file.mtimeNs, changed);
      expected.signal.throwIfAborted();
    };
    await verify();
    const verifyContent = async () => {
      const score = await readScore(expected.marker ? path.join(root, MARKER) : file);
      check(score.path === file && score.hash === expected.hash, changed);
      await verify();
    };
    if (edit) {
      check(digest(sourceBytes(request.before)) === expected.hash, changed);
      await verifyContent();
      // Re-entering the same note still advances the editor caret.
      if (hash === expected.hash) return { hash, id: current || null };
    }
    // A CLI and an open window may both have validated the same revision.
    // Reserve the short commit interval across processes, then check again.
    const lock = path.join(await subdir(root, '.ariolos', true), 'write.lock');
    let guard;
    try { guard = await exclusive(lock, h => h.writeFile(String(process.pid))); }
    catch (error) {
      if (error.code === 'EEXIST') throw new Error('Project locked. If a save was interrupted, check .ariolos/write.lock before retrying.');
      throw error;
    }
    const temp = path.join(root, '.ariolos-' + randomUUID() + '.tmp');
    const pending = [];
    let owned;
    try {
      await verify();
      // Jumping between two occurrences of identical music moves only the cursor.
      if (hash !== expected.hash) {
        const mode = Number(expected.file.mode & 0o777n);
        check(mode & 0o222, 'The score is read-only.');
        await fs.access(file, C.W_OK);
        owned = await exclusive(temp, async h => {
          await h.writeFile(bytes);
          await h.chmod(mode);
        });
      }
      if (edit) {
        // After undo, keep both futures in the archive. Replaying a copy of
        // the restored score here would lead undo into the abandoned future.
        current = (await appendSnapshot(root, request.before, current, pending)).id;
        id = (await appendSnapshot(root, source, null, pending, current)).id;
      }
      check(await readSnapshot(root, id) === source, 'The requested version changed.');
      check(digest(await readSnapshot(root, current)) === expected.hash,
        'There is no matching snapshot of the current score. Refresh before restoring.');
      if (owned) check(same(owned, await fs.lstat(temp)) && digest(await readFile(temp, SOURCE_LIMIT)) === hash,
        'Temporary score changed. Please try again.');
      await verifyContent();
      if (owned) {
        await replace(temp, file, verifyContent);
        owned = undefined;
      }
      pending.length = 0;
      // Never report a failed edit after a successful rename. If pruning fails,
      // the next snapshot will retry it.
      if (edit) {
        try {
          const expired = (await listHistory(root)).slice(50);
          if (expired.length && await folderIdentity(root) === expected.root) await removeSnapshots(root, expired);
        }
        catch {}
      }
      return { hash, id };
    } finally {
      if (owned) await unlinkOwned(temp, owned).catch(() => {});
      for (const entry of pending) {
        try {
          await readSnapshot(root, entry.id);
          await unlinkOwned(entry.file, entry.owned);
        } catch { /* Leave externally modified copies intact. */ }
      }
      await unlinkOwned(lock, guard).catch(() => {});
    }
  });
}

async function clearHistory(dir) {
  return historyWrite(dir, async root => removeSnapshots(root, await listHistory(root)));
}

async function writeExport(dir, name, bytes) {
  check(safeName(name) && OUTPUT.test(name), 'Choose a supported export filename.');
  const folder = await subdir(await directory(dir), 'exports', true);
  return numbered(folder, name, h => h.writeFile(bytes));
}

// A take is a frozen export. Never update it when the live score changes.
async function savePerformance(dir, source, midiBuffer, audioBuffer, format) {
  check(format === 'wav' || format === 'mp3', 'Choose WAV or MP3 for a performance.');
  for (const data of [midiBuffer, audioBuffer]) {
    check(data instanceof Uint8Array && data.length > 0 && data.length <= AUDIO_LIMIT,
      'Performance files must contain audio or MIDI data up to 128 MiB.');
  }
  const bytes = sourceBytes(source);
  const hash = digest(bytes);
  const root = await directory(dir);
  const verify = async () => {
    const current = await readScore(root);
    check(current.hash === hash, 'The score changed during export. Please try again.');
  };
  await verify();
  const parent = await subdir(root, 'performances', true);
  const created = new Date().toISOString();
  const stamp = created.replaceAll(':', '-');
  let folder;
  for (let n = 1; n <= 10000; n++) {
    const target = path.join(parent, n === 1 ? stamp : stamp + ' (' + n + ')');
    try { await fs.mkdir(target, { mode: 0o700 }); folder = target; break; }
    catch (error) { if (error.code !== 'EEXIST') throw error; }
  }
  check(folder, 'Unable to reserve a new performance folder.');
  const owned = await fs.lstat(folder);
  const written = [];
  try {
    await verify();
    const files = [[SCORE, bytes], ['performance.mid', midiBuffer], ['audio.' + format, audioBuffer]];
    for (const [name, data] of files) {
      check(same(owned, await fs.lstat(folder)), 'The performance folder changed.');
      const file = path.join(folder, name);
      written.push([file, await publish(file, h => h.writeFile(data))]);
    }
    await verify();
    return folder;
  } catch (error) {
    // Keep files added independently. Only remove the directory if still ours and empty.
    for (const [file, inode] of written.reverse()) await unlinkOwned(file, inode).catch(() => {});
    try {
      await directory(parent);
      if (same(owned, await fs.lstat(folder))) await fs.rmdir(folder);
    } catch {}
    throw error;
  }
}

function assetName(group, name) {
  return OUTPUT.test(name) || (group === 'performances' && /\.ly$/i.test(name));
}

async function listAssets(dir, groups = ASSET_DIRS) {
  const root = await directory(dir);
  const assets = [];
  let visited = 0;
  async function visit(parts) {
    const relative = parts.join('/');
    const folder = await subdir(root, relative);
    if (!folder) return;
    for await (const entry of await fs.opendir(folder)) {
      check(++visited <= 4096, 'Too many items in project output folders.');
      const name = entry.name;
      if (!safeName(name) || name.startsWith('.')) continue;
      if (entry.isDirectory()) {
        if (parts.length < 5) await visit([...parts, name]);
      } else if (entry.isFile() && assetName(parts[0], name)) {
        const s = await stat(path.join(folder, name));
        if (s?.isFile() && s.nlink === 1) assets.push({ name, relative: relative + '/' + name, size: s.size });
      }
    }
  }
  for (const group of ASSET_DIRS) if (groups.includes(group)) await visit([group]);
  return assets.sort((a, b) => a.relative.localeCompare(b.relative, 'en', { numeric: true }));
}

// The score saved beside the music is the recording's version. Only compare
// it when the user requests the recording list, never on a background poll.
async function describeTakes(dir, assets) {
  const index = new Map(assets.map(a => [a.relative, a]));
  for (const clip of assets) {
    const found = /^performances\/(\d{4}-\d\d-\d\dT)(\d\d)-(\d\d)-(\d\d\.\d{3}Z)(?: \(\d+\))?\/audio\.(wav|mp3)$/.exec(clip.relative);
    if (!found) continue;
    const created = found[1] + found[2] + ':' + found[3] + ':' + found[4];
    const prefix = clip.relative.slice(0, -clip.name.length);
    const members = [clip,index.get(prefix + SCORE),index.get(prefix + 'performance.mid')];
    if (!Number.isFinite(Date.parse(created)) || members.some(m => !m)) continue;
    try {
      const file = await resolveAsset(dir, prefix + SCORE);
      const hash = digest(await readFile(file, SOURCE_LIMIT));
      for (const member of members) member.take = { prefix, created, hash };
    } catch { /* Leave an incomplete take visible as individual files. */ }
  }
  return assets;
}

async function resolveAsset(dir, relative) {
  check(typeof relative === 'string', 'Select a project output.');
  const parts = relative.split('/');
  check(parts.length >= 2 && parts.length <= 6 && ASSET_DIRS.includes(parts[0])
    && parts.every(n => safeName(n) && !n.startsWith('.'))
    && assetName(parts[0], parts.at(-1)), 'Invalid project output path.');
  const name = parts.pop();
  const folder = await subdir(await directory(dir), parts.join('/'));
  check(folder, 'This output folder no longer exists.');
  const file = path.join(folder, name);
  regular(await fs.lstat(file), file);
  return file;
}

async function readAsset(dir, relative) {
  check(/\.(?:wav|mp3)$/i.test(relative), 'Select a WAV or MP3 file.');
  return readFile(await resolveAsset(dir, relative), AUDIO_LIMIT);
}

async function archiveProject(dir, dest, options = {}) {
  const score = await readScore(dir);
  check(score.project, 'Choose an Ariolos project folder.');
  const root = score.directory;
  const entries = [
    { name: SCORE, read: () => sourceBytes(score.source) },
    { name: MARKER, read: () => template(MARKER) }
  ];
  for (const name of DOCS) {
    const file = path.join(root, name);
    entries.push({ name, read: async () => (await stat(file)) ? readFile(file, SOURCE_LIMIT) : template(name) });
  }
  // Keep the project layout even when no optional files are shared.
  for (const folder of [...ASSET_DIRS, '.ariolos', HISTORY]) entries.push({ name: folder + '/' });
  const groups = ASSET_DIRS.filter(group => options[group] === true);
  if (groups.length) {
    for (const { relative } of await listAssets(root, groups)) {
      entries.push({ name: relative, read: async () => readFile(await resolveAsset(root, relative), AUDIO_LIMIT) });
    }
  }
  if (options.history === true) {
    for (const { id } of (await listHistory(root)).slice(0, 50)) {
      entries.push({ name: HISTORY + '/' + id, read: async () => sourceBytes(await readSnapshot(root, id)) });
    }
  }
  const write = h => writeZip(h, entries);
  if (!dest) return numbered(path.dirname(root), path.basename(root) + '.zip', write);
  const target = path.resolve(dest);
  check(safeName(path.basename(target)) && /\.zip$/i.test(target), 'Choose a .zip file.');
  await publish(target, write);
  return target;
}

module.exports = {
  createProject, readScore, folderIdentity, saveSnapshot, listHistory, historySteps, readSnapshot, restoreCopy, restoreSnapshot, commitEdit, clearHistory,
  writeNew, writeExport, savePerformance, listAssets, describeTakes, resolveAsset, readAsset, archiveProject, restoreDocs
};
