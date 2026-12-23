'use strict';

const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const { join } = require('node:path');
const { createHash } = require('node:crypto');
const { crc32, inflateRawSync } = require('node:zlib');
const project = require('../project.cjs');
const { writeZip } = require('../archive.cjs');

async function workspace(t) {
  const root = await fs.mkdtemp(join(__dirname, '.project-test-'));
  t.after(() => fs.rm(root, { force: true, recursive: true }));
  return root;
}

test('creation is exclusive, all entry points agree, and a renamed project remains portable', async t => {
  const root = await workspace(t);
  const dir = join(root, 'My project');
  const results = await Promise.allSettled([project.createProject(dir), project.createProject(dir)]);
  assert.equal(results.filter(r => r.status === 'fulfilled').length, 1);
  assert.equal(results.find(r => r.status === 'rejected').reason.code, 'EEXIST');
  const score = await project.readScore(dir);
  assert.deepEqual(await project.readScore(join(dir, 'Project.ariolos')), score);
  assert.deepEqual(await project.readScore(join(dir, 'score.ly')), score);
  assert.equal(score.project, true);
  assert.equal(score.hash, createHash('sha256').update(score.source).digest('hex'));
  assert.match(score.source, /\\new PianoStaff/);
  assert.match(score.source, /upper\.4 =/);
  for (const sub of ['exports', 'performances', '.ariolos/history']) {
    assert.deepEqual(await fs.readdir(join(dir, sub)), []);
  }
  assert.deepEqual(await project.restoreDocs(dir), []);
  await fs.unlink(join(dir, 'ARIOLOS.md'));
  await fs.writeFile(join(dir, 'AGENTS.md'), 'Custom');
  assert.deepEqual(await project.restoreDocs(dir), ['ARIOLOS.md']);
  assert.equal(await fs.readFile(join(dir, 'AGENTS.md'), 'utf8'), 'Custom');
  const moved = join(root, 'Moved');
  await fs.rename(dir, moved);
  assert.equal((await project.readScore(join(moved, 'Project.ariolos'))).hash, score.hash);
  await fs.writeFile(join(moved, 'Sketch.ly'), 'Independent');
  assert.equal((await project.readScore(join(moved, 'Sketch.ly'))).project, false);
  await fs.writeFile(join(moved, 'Project.ariolos'), '{"target":"../other.ly"}');
  await assert.rejects(project.readScore(join(moved, 'Project.ariolos')), /marker/);
  assert.equal((await project.readScore(moved)).hash, score.hash);
});

test('refuse non-UTF-8, oversized files and non-text input without overwriting existing folders', async t => {
  const root = await workspace(t);
  await assert.rejects(project.createProject(root), { code: 'EEXIST' });
  assert.deepEqual(await fs.readdir(root), []);
  const file = join(root, 'score.ly');
  await fs.writeFile(file, Buffer.from([0xc3, 0x28]));
  await assert.rejects(project.readScore(root), /UTF-8/);
  await fs.writeFile(file, 'a\0b');
  await assert.rejects(project.readScore(root), /UTF-8/);
  await fs.truncate(file, 4 * 1024 ** 2 + 1);
  await assert.rejects(project.readScore(file), /4 MiB/);
  await assert.rejects(project.createProject(join(root, 'invalid'), '\ud800'), /UTF-8/);
  await assert.rejects(fs.access(join(root, 'invalid')), { code: 'ENOENT' });
  await fs.writeFile(file, 'text');
  assert.equal((await project.readScore(file)).project, true);
  assert.deepEqual(await project.listHistory(root), []);
  assert.deepEqual(await project.listAssets(root), []);
});

test('adjacent duplicate snapshots are skipped, the newest 50 travel with a copy, restore is non-destructive', async t => {
  const root = await workspace(t);
  const dir = join(root, 'Project');
  const { source } = await project.createProject(dir);
  const results = await Promise.all(Array.from({ length: 5 }, () => project.saveSnapshot(dir, source)));
  assert.equal(new Set(results.map(r => r.id)).size, 1);
  await project.saveSnapshot(dir, source + '\n');
  await project.saveSnapshot(dir, source);
  assert.equal((await project.listHistory(dir)).length, 3);
  for (let i = 0; i < 50; i++) await project.saveSnapshot(dir, source + '% ' + i);
  const history = await project.listHistory(dir);
  assert.equal(history.length, 50);
  assert.equal(await project.readSnapshot(dir, history[0].id), source + '% 49');
  assert.equal(await project.readSnapshot(dir, history.at(-1).id), source + '% 0');
  assert.ok(history.every(({ time }) => new Date(time).toISOString() === time));
  await assert.rejects(project.readSnapshot(dir, results[0].id), { code: 'ENOENT' });
  await assert.rejects(project.restoreCopy(dir, '../../score.ly'), /Invalid/);
  const copy = join(root, 'Copy');
  await fs.cp(dir, copy, { recursive: true });
  const a = await project.restoreCopy(copy, history[0].id);
  const b = await project.restoreCopy(copy, history[0].id);
  assert.notEqual(a, b);
  assert.equal((await project.readScore(a)).source, source + '% 49');
  assert.equal((await project.readScore(copy)).source, source);
  const notes = join(copy, '.ariolos/history/notes.ly');
  const edited = join(copy, '.ariolos/history', history[0].id);
  await fs.writeFile(notes, 'private');
  await fs.writeFile(edited, 'manual edit');
  await assert.rejects(project.readSnapshot(copy, history[0].id), /edited/);
  assert.equal(await project.clearHistory(copy), 49);
  assert.equal(await fs.readFile(notes, 'utf8'), 'private');
  assert.equal(await fs.readFile(edited, 'utf8'), 'manual edit');
  assert.equal((await project.listHistory(dir)).length, 50);
});

test('history replacement rejects changed identities, links, missing backups and a different target', async t => {
  const root = await workspace(t);
  const dir = join(root, 'Project');
  const doc = await project.createProject(dir, 'current');
  const target = await project.saveSnapshot(dir, 'older');
  const current = await project.saveSnapshot(dir, doc.source);
  const expected = {
    root: await project.folderIdentity(dir), hash: doc.hash, current: current.id,
    file: await fs.lstat(doc.path, { bigint: true }), signal: new AbortController().signal
  };
  const restore = (changes = {}, source = 'older') =>
    project.restoreSnapshot(dir, target.id, source, { ...expected, ...changes });
  await assert.rejects(restore({ root: await project.folderIdentity(root) }), /folder changed/);
  await assert.rejects(restore({ current: target.id }), /matching snapshot/);
  await assert.rejects(restore({}, 'unverified'), /requested version changed/);
  await assert.rejects(restore({ signal: AbortSignal.abort() }), /aborted/);
  const backup = join(dir, '.ariolos/history', current.id);
  await fs.unlink(backup);
  await assert.rejects(restore(), { code: 'ENOENT' });
  await fs.writeFile(backup, doc.source);
  const original = join(root, 'original.ly');
  await fs.rename(doc.path, original);
  await fs.link(original, doc.path);
  await assert.rejects(restore(), /score changed/);
  await fs.unlink(doc.path);
  if (process.platform !== 'win32') {
    await fs.symlink(original, doc.path);
    await assert.rejects(restore(), /score changed/);
    await fs.unlink(doc.path);
  }
  await fs.copyFile(original, doc.path);
  await assert.rejects(restore(), /score changed/);
  assert.equal(await fs.readFile(doc.path, 'utf8'), doc.source);
  assert.equal(await fs.readFile(original, 'utf8'), doc.source);
  assert.deepEqual(await project.listHistory(dir), [current, target]);
});

test('a failed replacement cleans up its temporary score and leaves both snapshots intact', async t => {
  const root = await workspace(t);
  const doc = await project.createProject(join(root, 'Project'), 'current');
  const dir = doc.directory;
  const target = await project.saveSnapshot(dir, 'older');
  const current = await project.saveSnapshot(dir, doc.source);
  const before = await fs.readdir(dir);
  t.mock.method(fs, 'rename', async () => { throw new Error('simulated locked score'); });
  await assert.rejects(project.restoreSnapshot(dir, target.id, 'older', {
    root: await project.folderIdentity(dir), hash: doc.hash, current: current.id,
    file: await fs.lstat(doc.path, { bigint: true }), signal: new AbortController().signal
  }), /locked score/);
  assert.equal(await fs.readFile(doc.path, 'utf8'), doc.source);
  assert.deepEqual(await fs.readdir(dir), before);
  assert.deepEqual(await project.listHistory(dir), [current, target]);
});

test('a project can move with missing files, recreate folders, and recover a score', async t => {
  const root = await workspace(t);
  const original = join(root, 'Original');
  const { source } = await project.createProject(original);
  const saved = await project.saveSnapshot(original, source);
  await fs.unlink(join(original, 'score.ly'));
  await fs.unlink(join(original, 'Project.ariolos'));
  await fs.rmdir(join(original, 'exports'));
  await fs.rmdir(join(original, 'performances'));
  const moved = join(root, 'Moved');
  await fs.rename(original, moved);
  await assert.rejects(project.readScore(moved), { code: 'ENOENT' });
  assert.deepEqual(await project.listHistory(moved), [saved]);
  const copy = await project.restoreCopy(moved, saved.id);
  assert.equal((await project.readScore(copy)).source, source);
  await fs.rename(copy, join(moved, 'score.ly'));
  assert.equal((await project.readScore(moved)).source, source);
  assert.equal((await project.saveSnapshot(moved, source)).id, saved.id);
  await fs.rename(join(moved, '.ariolos'), join(moved, 'Previous'));
  const next = await project.saveSnapshot(moved, source + '% edit\n');
  assert.deepEqual(await project.listHistory(moved), [next]);
  assert.equal(await fs.readFile(join(moved, 'Previous/history', saved.id), 'utf8'), source);
  await project.writeExport(moved, 'Score.pdf', 'export');
  assert.equal((await project.listAssets(moved))[0].relative, 'exports/Score.pdf');
});

test('manual edits to the newest snapshot do not prevent future backups or get deleted', async t => {
  const dir = await workspace(t);
  const first = await project.saveSnapshot(dir, 'source');
  const changed = join(dir, '.ariolos/history', first.id);
  await fs.writeFile(changed, 'edited');
  const second = await project.saveSnapshot(dir, 'source');
  assert.notEqual(first.id, second.id);
  assert.equal(await project.readSnapshot(dir, second.id), 'source');
  assert.equal(await project.clearHistory(dir), 1);
  assert.equal(await fs.readFile(changed, 'utf8'), 'edited');
});

test('asset lookup never follows traversal paths and concurrent exports do not overwrite', async t => {
  const root = await workspace(t);
  await fs.writeFile(join(root, 'score.ly'), 'source');
  const paths = await Promise.all(['One', 'Two', 'Three'].map(b => project.writeExport(root, 'Song.wav', Buffer.from(b))));
  assert.equal(new Set(paths).size, 3);
  assert.deepEqual(await Promise.all(paths.map(f => fs.readFile(f, 'utf8'))), ['One', 'Two', 'Three']);
  await assert.rejects(project.writeNew(paths[0], 'another'), { code: 'EEXIST' });
  await fs.rename(join(root, 'exports'), join(root, 'older'));
  assert.deepEqual(await project.listAssets(root), []);
  await project.writeExport(root, 'First.pdf', Buffer.from('PDF'));
  await fs.mkdir(join(root, 'performances/Take 1'), { recursive: true });
  await fs.writeFile(join(root, 'performances/Take 1/music.mp3'), 'audio');
  await fs.writeFile(join(root, 'performances/Take 1/script.sh'), 'ignored');
  const items = await project.listAssets(root);
  assert.deepEqual(items.map(i => i.relative), ['exports/First.pdf', 'performances/Take 1/music.mp3']);
  assert.equal((await project.readAsset(root, items[1].relative)).toString(), 'audio');
  await assert.rejects(project.readAsset(root, items[0].relative));
  for (const relative of ['score.ly', 'exports/../score.ly', 'exports/../older/Song.wav', '/etc/test.wav',
    'exports/.private.wav', 'exports/..\\other.wav', 'performances/nul.mp3', 'exports/name:ads.wav']) {
    await assert.rejects(project.resolveAsset(root, relative));
    await assert.rejects(project.writeExport(root, relative, Buffer.from('x')));
  }
  await fs.truncate(join(root, 'performances/Take 1/music.mp3'), 128 * 1024 ** 2 + 1);
  await assert.rejects(project.readAsset(root, items[1].relative), /128 MiB/);
  const target = join(root, 'large.zip');
  await assert.rejects(project.archiveProject(root, target, { performances: true }), /128 MiB/);
  await assert.rejects(fs.access(target), { code: 'ENOENT' });
  assert.ok(!(await fs.readdir(root)).some(n => n.endsWith('.tmp')));
});

test('linked inputs, output ancestors and project-managed directories fail closed', async t => {
  const root = await workspace(t);
  const outside = join(root, 'Outside');
  const dir = join(root, 'Project');
  await fs.mkdir(outside);
  await fs.mkdir(dir);
  const outsideFile = join(outside, 'source.ly');
  await fs.writeFile(outsideFile, 'outside');
  await fs.link(outsideFile, join(dir, 'score.ly'));
  await assert.rejects(project.readScore(dir));
  await fs.unlink(join(dir, 'score.ly'));
  await fs.writeFile(join(dir, 'score.ly'), 'inside');
  const type = process.platform === 'win32' ? 'junction' : 'dir';
  for (const name of ['exports', '.ariolos', 'redirect']) await fs.symlink(outside, join(dir, name), type);
  await assert.rejects(project.writeExport(dir, 'test.pdf', 'data'));
  await assert.rejects(project.saveSnapshot(dir, 'score'));
  await assert.rejects(project.clearHistory(dir));
  await assert.rejects(project.createProject(join(dir, 'redirect/Project')));
  await assert.rejects(project.writeNew(join(dir, 'redirect/test.pdf'), 'data'));
  await assert.rejects(project.archiveProject(dir, join(dir, 'redirect/test.zip')));
  if (process.platform !== 'win32') {
    await fs.symlink(outsideFile, join(dir, 'AGENTS.md'));
    await assert.rejects(project.restoreDocs(dir));
    await assert.rejects(project.archiveProject(dir, join(root, 'test.zip')));
    await fs.symlink(outsideFile, join(dir, 'Ref.ly'));
    await assert.rejects(project.readScore(join(dir, 'Ref.ly')));
    await fs.mkdir(join(dir, 'performances'));
    await fs.symlink(outsideFile, join(dir, 'performances/music.wav'));
    await assert.rejects(project.readAsset(dir, 'performances/music.wav'));
  }
  assert.deepEqual(await fs.readdir(outside), ['source.ly']);
  assert.equal(await fs.readFile(outsideFile, 'utf8'), 'outside');
});

// Decode the archive here, including names, central directory offsets, compressed bytes and checksums.
async function unzip(filename) {
  const bytes = await fs.readFile(filename);
  const end = bytes.length - 22;
  assert.equal(bytes.readUInt32LE(end), 0x06054b50);
  let offset = bytes.readUInt32LE(end + 16);
  const files = new Map();
  for (let i = 0; i < bytes.readUInt16LE(end + 10); i++) {
    assert.equal(bytes.readUInt32LE(offset), 0x02014b50);
    const local = bytes.readUInt32LE(offset + 42);
    assert.equal(bytes.readUInt32LE(local), 0x04034b50);
    const length = bytes.readUInt16LE(offset + 28);
    const name = bytes.toString('utf8', offset + 46, offset + 46 + length);
    assert.equal(bytes.readUInt32LE(offset + 38) & 0x10, name.endsWith('/') ? 0x10 : 0);
    const start = local + 30 + length;
    assert.equal(bytes.toString('utf8', local + 30, start), name);
    const payload = bytes.subarray(start, start + bytes.readUInt32LE(offset + 20));
    const data = bytes.readUInt16LE(offset + 10) === 8 ? inflateRawSync(payload) : payload;
    assert.equal(data.length, bytes.readUInt32LE(offset + 24));
    assert.equal(crc32(data), bytes.readUInt32LE(offset + 16));
    files.set(name, data.toString('utf8'));
    offset += 46 + length;
  }
  assert.equal(offset, end);
  return files;
}

test('ZIP is portable, explicitly selective and never overwrites', async t => {
  const root = await workspace(t);
  const dir = join(root, 'Song');
  const { source } = await project.createProject(dir);
  const { id } = await project.saveSnapshot(dir, source);
  await fs.writeFile(join(dir, 'private.txt'), 'private');
  await fs.writeFile(join(dir, 'performances/hidden.py'), 'ignored');
  await fs.writeFile(join(dir, 'performances/Take.json'), '{}');
  await project.writeExport(dir, 'Étude.mp3', 'audio');
  const zip = await project.archiveProject(dir);
  const files = await unzip(zip);
  const folders = ['exports/', 'performances/', '.ariolos/', '.ariolos/history/'];
  assert.deepEqual([...files.keys()], ['score.ly', 'Project.ariolos', 'ARIOLOS.md', 'AGENTS.md', ...folders]);
  for (const folder of folders) assert.equal(files.get(folder), '');
  assert.equal(files.get('score.ly'), source);
  await assert.rejects(project.archiveProject(dir, zip), { code: 'EEXIST' });
  const second = await project.archiveProject(dir, undefined, { exports: true, performances: true, history: true });
  assert.notEqual(zip, second);
  const all = await unzip(second);
  assert.equal(all.size, 10);
  assert.equal(all.get('exports/Étude.mp3'), 'audio');
  assert.ok(!all.has('performances/Take.json'));
  assert.equal(all.get('.ariolos/history/' + id), source);
});

test('ZIP recreates a minimal project from a lone score without modifying the source folder', async t => {
  const root = await workspace(t);
  const dir = join(root, 'Minimal');
  await fs.mkdir(dir);
  const source = await fs.readFile(join(__dirname, '../templates/score.ly'), 'utf8');
  await fs.writeFile(join(dir, 'score.ly'), source);
  const entries = await unzip(await project.archiveProject(dir));
  assert.deepEqual(await fs.readdir(dir), ['score.ly']);
  const unpacked = join(root, 'Unpacked');
  await fs.mkdir(unpacked);
  for (const [file, text] of entries) {
    if (file.endsWith('/')) await fs.mkdir(join(unpacked, file), { recursive: true });
    else await fs.writeFile(join(unpacked, file), text);
  }
  assert.equal((await project.readScore(join(unpacked, 'Project.ariolos'))).source, source);
  assert.deepEqual(await project.restoreDocs(unpacked), []);
  assert.deepEqual(await project.listHistory(unpacked), []);
  assert.deepEqual(await project.listAssets(unpacked), []);
});

test('ZIP refuses unsafe and duplicate names across filesystems', async () => {
  const sink = { writeFile: async () => {} };
  const entry = name => ({ name, read: async () => Buffer.from('score') });
  for (const name of ['../foo', '/foo', 'drive:file', 'exports/..', 'exports//file', 'exports\\file']) {
    await assert.rejects(writeZip(sink, [entry(name)]), /Invalid project archive path/);
  }
  await assert.rejects(writeZip(sink, [entry('File.ly'), entry('file.ly')]), /Duplicate/);
  await assert.rejects(writeZip(sink, [entry('É'), entry('E\u0301')]), /Duplicate/);
  await assert.rejects(writeZip(sink, [entry('foo/'), entry('foo')]), /Duplicate/);
});

test('performances are self-contained, unique and included only in a requested archive', async t => {
  const root = await workspace(t);
  const dir = join(root, 'Session');
  const { source, hash, path: file } = await project.createProject(dir);
  const audio = Buffer.from('wav data'), midi = Buffer.from('midi data');
  const clock = t.mock.method(Date.prototype, 'toISOString', () => '2026-12-15T12:34:56.789Z');
  const takes = await Promise.all(['wav', 'mp3'].map(format => project.savePerformance(dir, source, midi, audio, format)));
  clock.mock.restore();
  assert.notEqual(takes[0], takes[1]);
  assert.ok(takes.some(take => take.endsWith(' (2)')));
  const assets = await project.listAssets(dir);
  assert.equal(assets.length, 6);
  for (const [i, folder] of takes.entries()) {
    const format = ['wav', 'mp3'][i];
    assert.deepEqual((await fs.readdir(folder)).sort(), ['audio.' + format, 'performance.mid', 'score.ly']);
    assert.deepEqual(await fs.readFile(join(folder, 'performance.mid')), midi);
    const recording = assets.find(item => item.name === 'audio.' + format);
    assert.deepEqual(await project.readAsset(dir, recording.relative), audio);
  }
  await fs.writeFile(file, source + '% subsequent change');
  assert.equal(await fs.readFile(join(takes[0], 'score.ly'), 'utf8'), source);
  const omitted = await unzip(await project.archiveProject(dir));
  const included = await unzip(await project.archiveProject(dir, undefined, { performances: true }));
  for (const asset of assets) {
    assert.ok(!omitted.has(asset.relative));
    assert.equal(included.get(asset.relative), await fs.readFile(join(dir, asset.relative), 'utf8'));
  }
});

test('performance export rejects stale scores and unsafe destinations', async t => {
  const root = await workspace(t);
  const dir = join(root, 'Project');
  const { source } = await project.createProject(dir);
  const data = Buffer.from('data');
  const save = (text, format) => project.savePerformance(dir, text, data, data, format);
  await assert.rejects(save(source + '% stale', 'wav'), /score changed/);
  await assert.rejects(save(source, '../other.mp3'), /WAV or MP3/);
  await assert.rejects(project.savePerformance(dir, source, data, Buffer.alloc(0), 'wav'));
  assert.deepEqual(await fs.readdir(join(dir, 'performances')), []);
  await fs.rmdir(join(dir, 'performances'));
  const outside = join(root, 'Outside');
  await fs.mkdir(outside);
  await fs.symlink(outside, join(dir, 'performances'), process.platform === 'win32' ? 'junction' : 'dir');
  await assert.rejects(save(source, 'wav'));
  assert.deepEqual(await fs.readdir(outside), []);
});

test('an interrupted performance write rolls back only its own files', async t => {
  const root = await workspace(t);
  const dir = join(root, 'Project');
  const { source, path: file } = await project.createProject(dir);
  const data = Buffer.from('data');
  const link = fs.link;
  const parent = join(dir, 'performances');
  const diskFull = t.mock.method(fs, 'link', async (src, dest) => {
    if (dest.endsWith('audio.wav')) throw Object.assign(new Error('disk full'), { code: 'ENOSPC' });
    return link(src, dest);
  });
  await assert.rejects(project.savePerformance(dir, source, data, data, 'wav'), { code: 'ENOSPC' });
  diskFull.mock.restore();
  assert.deepEqual(await fs.readdir(parent), []);
  const edit = t.mock.method(fs, 'link', async (src, dest) => {
    if (dest.endsWith('audio.wav')) {
      await fs.writeFile(file, source + '% edit while exporting');
      await fs.writeFile(join(dest, '..', 'private.txt'), 'preserve me');
    }
    return link(src, dest);
  });
  await assert.rejects(project.savePerformance(dir, source, data, data, 'wav'), /score changed/);
  edit.mock.restore();
  const [folder] = await fs.readdir(parent);
  assert.deepEqual(await fs.readdir(join(parent, folder)), ['private.txt']);
  assert.equal(await fs.readFile(join(parent, folder, 'private.txt'), 'utf8'), 'preserve me');
});

test('takes use the archived score itself and tolerate incomplete folders', async t => {
  const root = await workspace(t);
  const dir = join(root, 'Example');
  const {source,hash} = await project.createProject(dir);
  const data = Buffer.from('data');
  const location = await project.savePerformance(dir,source,data,data,'mp3');
  await fs.writeFile(join(location,'extra.mp3'),data);
  const list = async () => project.describeTakes(dir,await project.listAssets(dir));
  const assets = await list();
  assert.equal(assets.filter(item=>item.take?.hash===hash).length,3);
  assert.equal(assets.find(item=>item.name==='extra.mp3').take,undefined);
  await fs.writeFile(join(location,'score.ly'),source+'% changed');
  assert.equal((await list()).filter(item=>item.take?.hash===hash).length,0);
  await fs.unlink(join(location,'performance.mid'));
  assert.equal((await list()).filter(item=>item.take).length,0);
  assert.equal((await list()).length,3);
});

test('a Windows volume without links and a score another program holds open still save', async t => {
  const root = await workspace(t);
  const code = name => Object.assign(new Error(name), { code: name });
  const link = t.mock.method(fs, 'link', async () => { throw code('EISDIR'); });
  const dir = join(root, 'Stick');
  await project.createProject(dir);
  assert.ok(link.mock.callCount() > 0);
  link.mock.restore();

  const before = await project.readScore(dir);
  const real = fs.rename, platform = Object.getOwnPropertyDescriptor(process, 'platform');
  t.after(() => Object.defineProperty(process, 'platform', platform));
  let failures = ['EBUSY', 'EPERM'];
  t.mock.method(fs, 'rename', async (from, to) => {
    // The platform counts only while the failed attempt is judged.
    Object.defineProperty(process, 'platform', failures.length ? { ...platform, value: 'win32' } : platform);
    if (failures.length) throw code(failures.shift());
    return real(from, to);
  });
  const commit = async (from, to) => project.commitEdit(dir, from.source, to, {
    file: await fs.lstat(from.path, { bigint: true }), root: await project.folderIdentity(dir),
    hash: from.hash, signal: new AbortController().signal, marker: true,
  });
  const next = before.source + '% saved\n';
  await commit(before, next);
  assert.equal(failures.length, 0);
  assert.equal((await project.readScore(dir)).source, next);
  Object.defineProperty(process, 'platform', platform);
  const now = await project.readScore(dir);
  failures = ['ENOSPC'];
  await assert.rejects(commit(now, before.source), { code: 'ENOSPC' });
  Object.defineProperty(process, 'platform', platform);
  assert.equal((await project.readScore(dir)).source, next);
});
