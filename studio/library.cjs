'use strict';

const fs = require('node:fs/promises');
const { constants: C } = require('node:fs');
const path = require('node:path');
const { listHistory } = require('./project.cjs');

const order = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' });
const id = stat => stat.dev + '/' + stat.ino;
const regular = (stat, max) => stat.isFile() && stat.nlink === 1 && stat.size <= max;
const score = stat => regular(stat, 4 * 1024 ** 2);
const changed = () => new Error('The library folder changed. Please select it again.');

function visible(name) {
  return !!name && !name.startsWith('.') && name.isWellFormed() &&
    !/[\\/:\x00-\x1f\x7f]|[. ]$/.test(name) && Buffer.byteLength(name) <= 255 &&
    !/^(?:con|prn|aux|nul|com[1-9]|lpt[1-9])(?:\.|$)/i.test(name);
}

// Verify all directory components, including the parents of the granted root.
// macOS maintains the /var and /tmp aliases used by native file dialogs.
async function directory(dir) {
  const volume = path.parse(dir).root;
  let here = volume;
  for (const part of dir.slice(volume.length).split(path.sep).filter(Boolean)) {
    here = path.join(here, part);
    if (process.platform === 'darwin' && ['/var', '/tmp', '/etc'].includes(here)) here = await fs.realpath(here);
    if (!(await fs.lstat(here)).isDirectory()) throw changed();
  }
  return here;
}

// Inspect only the bounded marker and score metadata. No score parsing, subprocess
// or recursive project discovery is needed to display one row.
async function marked(dir) {
  const marker = path.join(dir, 'Project.ariolos');
  try {
    const before = await fs.lstat(marker);
    if (!regular(before, 4096)) return false;
    const file = await fs.open(marker, C.O_RDONLY | (C.O_NOFOLLOW || 0) | (C.O_NONBLOCK || 0));
    try {
      const current = await file.stat();
      if (id(current) !== id(before) || !regular(current, 4096)) return false;
      const bytes = Buffer.alloc(4097);
      const { bytesRead } = await file.read(bytes);
      if (bytesRead !== current.size) return false;
      const data = JSON.parse(new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(bytes.subarray(0, bytesRead)));
      if (data?.format !== 'ariolos-project' || data.version !== 1) return false;
    } finally { await file.close(); }
    try { return score(await fs.lstat(path.join(dir, 'score.ly'))); }
    catch (error) {
      if (error.code === 'ENOENT') return (await listHistory(dir)).length > 0;
      throw error;
    }
  } catch { return false; } // A malformed or inaccessible project is still an ordinary folder.
}

async function resolve(root, relative) {
  if (!root) throw new Error('Choose a library folder first.');
  if (typeof relative !== 'string' || relative.length > 4096 ||
      (relative && !relative.split('/').every(visible))) throw new Error('Invalid library path.');
  const folder = await directory(root.path);
  if (id(await fs.lstat(folder, {bigint: true})) !== root.id) throw changed();
  const file = path.join(folder, relative);
  if (relative) await directory(path.dirname(file));
  const stat = await fs.lstat(file, {bigint: true});
  if (stat.isSymbolicLink() || !relative && id(stat) !== root.id) throw changed();
  return { file, stat };
}

class Library {
  #root;
  #selection;

  async select(input) {
    if (typeof input !== 'string' || !path.isAbsolute(input)) throw new Error('Choose a local directory.');
    return this.#replace(path.resolve(input));
  }

  // A project chosen on its own does not grant macOS access to siblings.
  // Reuse an existing library selection without opening a new parent.
  async enclosing(project) {
    if (!this.#root) return null;
    const relative = path.relative(this.#root.path, path.dirname(project));
    if (path.isAbsolute(relative) || relative === '..' || relative.startsWith('..' + path.sep)) return null;
    return this.browse(relative.split(path.sep).join('/'));
  }

  async parent() {
    const root = this.#root;
    if (!root) throw new Error('Choose a library folder first.');
    const parent = path.dirname(root.path);
    if (parent === root.path) throw new Error('Already at the filesystem root.');
    return this.#replace(parent, root);
  }

  async #replace(input, previous) {
    const selection = this.#selection = Symbol();
    // Only the explicit Up action may move beyond the original selection.
    // Keep that selection until both directories have passed their checks.
    if (previous) await resolve(previous, '');
    const folder = await directory(input);
    const root = { path: folder, id: id(await fs.lstat(folder, {bigint: true})) };
    const result = await this.#list(root, '');
    if (previous) await resolve(previous, '');
    if (selection !== this.#selection) throw changed();
    this.#root = root;
    return result;
  }

  async browse(relative) {
    const root = this.#root;
    const result = await this.#list(root, relative);
    if (root !== this.#root) throw changed();
    return result;
  }

  async #list(root, relative) {
    const { file, stat } = await resolve(root, relative);
    if (!stat.isDirectory()) throw new Error('Choose a folder.');
    const entries = [];
    let scanned = 0, truncated = false;
    for await (const item of await fs.opendir(file)) {
      if (++scanned > 1024 || entries.length >= 256) { truncated = true; break; }
      const name = item.name;
      if (!visible(name) || !item.isDirectory()) continue;
      const child = path.join(file, name);
      const info = await fs.lstat(child).catch(() => null);
      const row = { name, path: child, relative: relative ? relative + '/' + name : name, project: false };
      if (info?.isDirectory()) row.project = await marked(child);
      else continue;
      entries.push(row);
    }
    if (id((await resolve(root, relative)).stat) !== id(stat)) throw changed();
    entries.sort((a,b) => Number(b.project) - Number(a.project) || order.compare(a.name, b.name));
    return { rootName: path.basename(root.path) || root.path, relative, directoryPath: file,
      canGoUp: path.dirname(file) !== file, entries, ...(truncated && {truncated}) };
  }

  async directory(relative) {
    const root = this.#root;
    const { file, stat } = await resolve(root, relative);
    if (root !== this.#root || !stat.isDirectory()) throw changed();
    return file;
  }

  async target(relative) {
    const root = this.#root;
    const { file, stat } = await resolve(root, relative);
    if (!stat.isDirectory() || !await marked(file)) throw new Error('Select an Ariolos project.');
    const current = await resolve(root, relative);
    if (root !== this.#root || id(current.stat) !== id(stat)) throw changed();
    return file;
  }
}

module.exports = { Library };
