'use strict';

const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const { join, parse } = require('node:path');
const { Library } = require('../library.cjs');
const project = require('../project.cjs');

async function workspace(t) {
  const temp = await fs.mkdtemp(join(__dirname, '.library-'));
  // The hard-link fixture can race two unlinks of one inode on macOS.
  // Retry transient cleanup errors, but still fail on a persistent one.
  t.after(() => fs.rm(temp, { recursive: true, force: true, maxRetries: 3, retryDelay: 75 }));
  const root = join(temp, 'My scores');
  await fs.mkdir(root);
  return { root, temp, lib: new Library() };
}

test('opening an individual project only refreshes a library already covering its parent', async t => {
  const { root, lib } = await workspace(t);
  const album = join(root, 'Album');
  await fs.mkdir(album);
  const child = join(album, 'Suite');
  await project.createProject(child);
  assert.equal(await lib.enclosing(child), null);
  await lib.select(root);
  assert.equal((await lib.enclosing(child)).directoryPath, album);
  assert.equal((await lib.enclosing(album)).directoryPath, root);
  assert.equal(await lib.enclosing(join(root + ' 2', 'Other')), null);
  assert.equal(await lib.enclosing(root), null);
  assert.equal((await lib.browse('')).directoryPath, root);
});

test('library lists one level, sorted naturally, and opens checked files inside the selected tree', async t => {
  const { root, lib } = await workspace(t);
  const album = join(root, 'Album');
  await fs.mkdir(album);
  await fs.writeFile(join(root, 'Duo.ly'), 'work in progress');
  await fs.writeFile(join(root, 'Notes.md'), 'unrelated');
  await fs.writeFile(join(root, '.hidden.ly'), 'hidden');
  await fs.mkdir(join(root, '.git'));
  const child = join(album, 'Suite 10');
  await project.createProject(child);
  await fs.mkdir(join(album, 'Suite 2'));
  const view = await lib.select(root);
  assert.equal(view.rootName, 'My scores');
  assert.equal(view.relative, '');
  assert.equal(view.directoryPath, root);
  assert.equal(view.canGoUp, true);
  assert.deepEqual(view.entries, [
    { name: 'Album', path: album, relative: 'Album', project: false },
  ]);
  assert.equal(await lib.directory(''), root);
  assert.equal(await lib.directory('Album'), album);
  await assert.rejects(lib.target('Duo.ly'));
  await assert.rejects(lib.target('Album'));
  await assert.rejects(lib.directory('Duo.ly'));
  const inner = await lib.browse('Album');
  assert.equal(inner.relative, 'Album');
  assert.equal(inner.directoryPath, album);
  assert.equal(inner.canGoUp, true);
  assert.deepEqual(inner.entries.map(row => row.name), ['Suite 10', 'Suite 2']);
  assert.deepEqual(inner.entries[0], { name: 'Suite 10', relative: 'Album/Suite 10', path: child, project: true });
  assert.equal(await lib.target('Album/Suite 10'), child);
  await lib.select(child);
  assert.equal(await lib.target(''), child);
  await assert.rejects(lib.target('Duo.ly'));
});

test('Up moves one filesystem level at a time and keeps project paths relative to the new root', async t => {
  const { root, temp, lib } = await workspace(t);
  const album = join(root, 'Album');
  const suite = join(root, 'Suite');
  await fs.mkdir(album);
  await project.createProject(suite);
  await assert.rejects(lib.parent(), /first/);
  await lib.select(album);
  await assert.rejects(lib.browse('..'));
  const collection = await lib.parent();
  assert.equal(collection.directoryPath, root);
  assert.equal(collection.relative, '');
  assert.deepEqual(collection.entries.map(x => x.relative), ['Suite', 'Album']);
  assert.equal(await lib.target('Suite'), suite);
  assert.equal((await lib.browse('Album')).directoryPath, album);
  await lib.browse('');
  assert.equal((await lib.parent()).directoryPath, temp);
  assert.equal((await lib.browse('My scores/Album')).directoryPath, album);
});

test('Up is disabled at the filesystem root', async t => {
  const volume = parse(process.cwd()).root;
  const lib = new Library();
  // Avoid enumerating any folders outside the test fixture.
  t.mock.method(fs, 'opendir', async dir => { assert.equal(dir, volume); return []; });
  const view = await lib.select(volume);
  assert.equal(view.canGoUp, false);
  assert.equal(view.directoryPath, volume);
  await assert.rejects(lib.parent(), /filesystem root/);
  assert.equal(await lib.directory(''), volume);
});

test('an unreadable parent leaves the current folder available', async t => {
  const { root, temp, lib } = await workspace(t);
  const view = await lib.select(root);
  const open = fs.opendir;
  t.mock.method(fs, 'opendir', async dir => {
    if (dir === temp) throw Object.assign(new Error('Access denied'), {code:'EACCES'});
    return open(dir);
  });
  await assert.rejects(lib.parent(), {code:'EACCES'});
  assert.deepEqual(await lib.browse(''), view);
});

test('Up rejects a source folder replaced during enumeration and cannot supersede a newer selection', async t => {
  const { root, temp, lib } = await workspace(t);
  const moved = join(temp, 'Old');
  await lib.select(root);
  const open = fs.opendir;
  const change = t.mock.method(fs, 'opendir', async dir => {
    assert.equal(dir, temp);
    await fs.rename(root, moved);
    await fs.mkdir(root);
    return open(dir);
  });
  await assert.rejects(lib.parent(), /changed/);
  change.mock.restore();
  await assert.rejects(lib.directory(''), /changed/);
  await lib.select(moved);
  await Promise.all([assert.rejects(lib.parent(), /changed/), lib.select(root)]);
  assert.equal(await lib.directory(''), root);
});

test('marker and score are checked on open, recovery with a missing score requires actual history', async t => {
  const { root, lib } = await workspace(t);
  const dir = join(root, 'Partita');
  const doc = await project.createProject(dir);
  const marker = join(dir, 'Project.ariolos');
  const original = await fs.readFile(marker);
  await lib.select(root);
  const recognized = async () => (await lib.browse('')).entries[0].project;
  assert.equal(await recognized(), true);
  await fs.writeFile(marker, '{"path":"../not-the-score.ly"}');
  assert.equal(await recognized(), false);
  await assert.rejects(lib.target('Partita'));
  await fs.writeFile(marker, '\ufeff' + original);
  assert.equal(await recognized(), false);
  await assert.rejects(project.readScore(marker));
  await fs.writeFile(marker, original);
  await fs.unlink(doc.path);
  assert.equal(await recognized(), false);
  await assert.rejects(lib.target('Partita'));
  await project.saveSnapshot(dir, doc.source);
  assert.equal(await recognized(), true);
  assert.equal(await lib.target('Partita'), dir);
  await fs.writeFile(marker, ' '.repeat(4096) + original);
  assert.equal(await recognized(), false);
});

test('path traversal, absolute paths and hidden entries are refused for every action', async t => {
  const { root, lib } = await workspace(t);
  await assert.rejects(lib.browse(''));
  await assert.rejects(lib.select('relative'));
  await project.createProject(join(root, '.private'));
  await fs.writeFile(join(root, 'Notes.md'), 'Secret');
  await lib.select(root);
  for (const relative of ['..', '../outside', './Duo.ly', root, '/tmp', '.private', '.private/score.ly',
    'foo//bar', 'x/', 'abc/..', 'a\\b', 'C:/Music', 'C:secret.ly', 'nul.ly', 'x\0y', false, null, [], {}, 0]) {
    await assert.rejects(lib.browse(relative));
    await assert.rejects(lib.directory(relative));
    await assert.rejects(lib.target(relative));
  }
  await assert.rejects(lib.target('Notes.md'));
});

test('symlinked folders and scores, hard links and replaced roots stay out of reach', async t => {
  const { root, temp, lib } = await workspace(t);
  const outside = join(temp, 'Outside');
  const external = await project.createProject(outside);
  const dir = join(root, 'Project');
  const doc = await project.createProject(dir);
  await lib.select(root);
  // File links need a special right on Windows, folder junctions do not.
  const files = process.platform !== 'win32';
  await fs.symlink(outside, join(root, 'Alias'), files ? 'dir' : 'junction');
  if (files) await fs.symlink(external.path, join(root, 'Alias.ly'), 'file');
  await fs.link(external.path, join(root, 'Twin.ly'));
  await fs.unlink(doc.path);
  if (files) await fs.symlink(external.path, doc.path, 'file');
  assert.deepEqual((await lib.browse('')).entries.map(row => [row.name, row.project]), [['Project', false]]);
  for (const relative of ['Alias','Alias/score.ly','Alias.ly','Twin.ly','Project','Project/score.ly']) {
    await assert.rejects(lib.target(relative));
  }
  await assert.rejects(lib.select(join(root, 'Alias')));
  await assert.rejects(lib.browse('Alias'));
  await assert.rejects(lib.directory('Alias'));
  await fs.rename(root, join(temp, 'Old'));
  await fs.mkdir(root);
  await project.createProject(join(root,'Project'));
  await assert.rejects(lib.target('Project'), /changed/);
  await assert.rejects(lib.browse(''), /changed/);
  await assert.rejects(lib.directory(''), /changed/);
  await assert.rejects(lib.parent(), /changed/);
});

test('listing stops at the result budget and reports that it is partial', async t => {
  const { root, lib } = await workspace(t);
  for (let i=0; i<260; i++) await fs.mkdir(join(root, 'Piece ' + i));
  const view = await lib.select(root);
  assert.equal(view.entries.length, 256);
  assert.equal(view.truncated, true);
});
