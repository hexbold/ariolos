'use strict';

const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const { join } = require('node:path');
const execFile = require('node:util').promisify(require('node:child_process').execFile);
const project = require('../project.cjs');
const engine = require('../engine.cjs');
const { emptyScore } = require('../templates.cjs');
const { Session, applyEdit } = require('../session.cjs');

const piano = emptyScore('piano', 'Study');
const focus = { stream: 'upper', bar: '1', index: 0, head: 0 };
const input = { ...focus, action: 'input', pitch: "c'", duration: '4' };
const sourceChange = source => ({ action: 'source', source });

async function setup(t, overrides = {}) {
  const root = await fs.mkdtemp(join(__dirname, '.edit-'));
  const dir = join(root, 'Project');
  const doc = await project.createProject(dir, piano);
  const first = Promise.withResolvers();
  const ready = [];
  const session = new Session((name, data) => {
    if (name === 'ready') { ready.push(data); first.resolve(); }
    if (name === 'error') first.reject(new Error(data.message));
  }, { ...engine, ...overrides });
  t.after(async () => {
    session.close();
    await session.historyQueue;
    await fs.rm(root, { force: true, recursive: true });
  });
  await session.open(dir);
  await first.promise;
  await session.historyQueue;
  return { root, dir, file: doc.path, hash: doc.hash, ready, session, lock: join(dir, '.ariolos/write.lock') };
}

test('one candidate gives one ready event, matching file, note anchors, playback and history', async t => {
  const { dir, file, hash, ready, session } = await setup(t);
  assert.equal(ready[0].source, piano);
  assert.equal(ready[0].hash, hash);
  assert.ok(ready[0].pages[0].anchors.some(a => a.role === 'rest' && a.a === 'n:upper.1:0'));
  const before = await session.historyState();
  const original = await fs.stat(file);
  const noop = await session.edit(hash, { ...input, pitch: 'r', duration: '1' });
  assert.deepEqual(noop, { hash, focus, id: before.current });
  assert.deepEqual(ready[1].editFocus, focus);
  assert.equal((await fs.stat(file)).ino, original.ino);
  assert.deepEqual(await session.historyState(), before);
  const saved = await session.edit(hash, input);
  await session.poll();
  assert.equal(ready.length, 3);
  const current = await project.readScore(dir);
  assert.equal(current.source, piano.replace('R1', "c'4 r4 r2"));
  assert.equal(current.hash, saved.hash);
  assert.notEqual(saved.hash, hash);
  assert.deepEqual(saved.focus, focus);
  assert.deepEqual(ready[2].editFocus, focus);
  assert.equal(ready[2].hash, current.hash);
  assert.equal(ready[2].source, current.source);
  assert.ok(ready[2].pages[0].anchors.some(a => a.role === 'note_head' && a.a === 'n:upper.1:0/h0'));
  assert.deepEqual(ready[2].midi, (await engine.playback(current.source)).midi);
  assert.equal((await fs.stat(file)).mode, original.mode);
  const history = await session.historyState();
  assert.equal(history.history.length, 2);
  assert.equal(history.current, saved.id);
  assert.equal(history.previous, before.current);
  await assert.rejects(session.edit(hash, input), /refresh/);
  await session.restore(history.previous, saved.hash);
  assert.equal((await session.historyState()).next, saved.id);
  await session.restore(saved.id, hash);
  assert.equal((await project.readScore(dir)).source, current.source);
  await session.restore(history.previous, saved.hash);
  const branch = await session.edit(hash, sourceChange(piano.replace('Study', 'Variation')));
  const updated = await session.historyState();
  assert.equal(ready.at(-1).editFocus, null);
  assert.equal(updated.next, null);
  assert.equal(updated.current, branch.id);
  await session.restore(updated.previous, branch.hash);
  assert.equal((await project.readScore(dir)).source, piano);
  assert.equal((await session.historyState()).next, branch.id);
});

async function branchedScore(t) {
  const { dir, hash, session } = await setup(t);
  const start = await session.historyState();
  const c = await session.edit(hash, input);
  const cd = await session.edit(c.hash, { ...input, index: 1, pitch: "d'" });
  const cde = await session.edit(cd.hash, { ...input, index: 2, pitch: "e'" });
  const latest = await session.historyState();
  assert.equal(latest.previous, cd.id);
  await session.restore(latest.previous, latest.hash);
  assert.equal((await session.historyState()).next, cde.id);
  const cf = await session.edit(cd.hash, { ...focus, action: 'pitch', index: 1, pitch: "f'" });
  return { dir, session, start, c, cd, cde, cf };
}

// Follow only the same previous/next links the desktop arrows use. The
// chronological list may also contain versions from a discarded branch.
async function follow(session, direction, expected) {
  const state = await session.historyState();
  const id = state[direction];
  assert.ok(id, direction + ' must be available');
  assert.equal(id, expected.id);
  await session.restore(id, state.hash);
  const current = await session.historyState();
  assert.equal(current.current, id);
  assert.equal(current[direction === 'previous' ? 'next' : 'previous'], state.current);
  assert.equal(current.hash, expected.hash);
  const doc = await session.currentScore();
  assert.equal(doc.source, await project.readSnapshot(doc.directory, expected.id));
  assert.equal(await fs.readFile(doc.path, 'utf8'), doc.source);
  return current;
}

test('undo twice and redo twice follow CF through CD to C without revisiting the discarded CDE', async t => {
  const { dir, session, start, c, cd, cde, cf } = await branchedScore(t);
  const branch = await session.historyState();
  assert.equal(branch.current, cf.id);
  assert.equal(branch.next, null);
  assert.equal((await session.currentScore()).source, piano.replace('R1', "c'4 f'4 r2"));
  await follow(session, 'previous', cd);
  const firstNote = await follow(session, 'previous', c);
  assert.equal(firstNote.previous, start.current);
  await follow(session, 'next', cd);
  const tip = await follow(session, 'next', cf);
  assert.equal(tip.next, null);
  assert.ok(tip.history.some(entry => entry.id === cde.id));
  const discarded = piano.replace('R1', "c'4 d'4 e'4 r4");
  assert.equal(await project.readSnapshot(dir, cde.id), discarded);
  const copy = await project.restoreCopy(dir, cde.id);
  assert.equal(await fs.readFile(copy, 'utf8'), discarded);
  assert.equal((await project.readScore(dir)).hash, cf.hash);
  assert.deepEqual(await session.historyState(), tip);
});

test('a fresh session opening saved CF still undoes through CD to C and can redo to CF', async t => {
  const { dir, session, c, cd, cde, cf } = await branchedScore(t);
  session.close();
  await session.historyQueue;
  const ready = Promise.withResolvers();
  const reopened = new Session((name, data) => {
    if (name === 'ready') ready.resolve(data);
    if (name === 'error') ready.reject(new Error(data.message));
  });
  try {
    await reopened.open(join(dir, 'Project.ariolos'));
    assert.equal((await ready.promise).hash, cf.hash);
    const tip = await reopened.historyState();
    assert.equal(tip.current, cf.id);
    assert.equal(tip.next, null);
    await follow(reopened, 'previous', cd);
    await follow(reopened, 'previous', c);
    await follow(reopened, 'next', cd);
    assert.deepEqual(await follow(reopened, 'next', cf), tip);
    assert.equal(await project.readSnapshot(dir, cde.id), piano.replace('R1', "c'4 d'4 e'4 r4"));
  } finally {
    reopened.close();
    await reopened.historyQueue;
  }
});

test('revisiting an archived future keeps its own redo and a missing fork never falls through to another version', async t => {
  const { dir, session, cd, cde, cf } = await branchedScore(t);
  await session.restore(cde.id, cf.hash);
  assert.equal((await session.historyState()).next, null);
  await follow(session, 'previous', cd);
  await follow(session, 'next', cde);
  await session.restore(cf.id, cde.hash);
  await follow(session, 'previous', cd);
  // Repeating the same edit from the fork creates a distinct position in
  // the archive, even if it matches the last saved music.
  const again = await session.edit(cd.hash, { ...focus, action: 'pitch', index: 1, pitch: "f'" });
  assert.equal(again.hash, cf.hash);
  assert.notEqual(again.id, cf.id);
  assert.equal((await session.historyState()).previous, cd.id);
  await fs.unlink(join(dir, '.ariolos/history', cd.id));
  const history = await session.historyState();
  assert.equal(history.previous, null);
  assert.equal(history.next, null);
  assert.equal(history.current, again.id);
  assert.equal(await project.readSnapshot(dir, cf.id), (await session.currentScore()).source);
});

test('CLI validates both versions, requires a valid marker and rejects stale hashes', async t => {
  const { dir, file, hash, session } = await setup(t);
  session.close();
  await project.clearHistory(dir);
  const bad = sourceChange(piano.replace('R1', "e'4"));
  await assert.rejects(applyEdit(dir, hash, bad), e => e.verdict?.errors.length > 0);
  assert.deepEqual(await project.listHistory(dir), []);
  const saved = await applyEdit(dir, hash, { action: 'append', stream: 'lower' });
  assert.deepEqual(saved.focus, { stream: 'lower', bar: '2', index: 0, head: 0 });
  const current = await project.readScore(dir);
  assert.equal(current.hash, saved.hash);
  assert.equal((await engine.inspect(current.source)).bars, 2);
  const history = await project.listHistory(dir);
  assert.equal(history.length, 2);
  assert.equal(await project.readSnapshot(dir, history[1].id), piano);
  assert.equal(await project.readSnapshot(dir, saved.id), current.source);
  await assert.rejects(applyEdit(dir, hash, input), /changed/);
  await assert.rejects(applyEdit(dir, null, input), /changed/);
  const marker = join(dir, 'Project.ariolos');
  await fs.writeFile(marker, '{}');
  await assert.rejects(applyEdit(dir, saved.hash, input), /marker/);
  await fs.unlink(marker);
  await assert.rejects(applyEdit(dir, saved.hash, input), { code: 'ENOENT' });
  await project.createProject(marker, current.source);
  await assert.rejects(applyEdit(dir, saved.hash, input), /editable project/);
  assert.equal((await project.readScore(marker)).source, current.source);
  assert.equal(await fs.readFile(file, 'utf8'), current.source);
  assert.deepEqual(await project.listHistory(dir), history);
});

test('independent CLI writers cannot both publish an edit against the same events hash', async t => {
  const { dir, session, lock } = await setup(t);
  session.close();
  const cli = async (...args) => {
    try {
      const { stdout } = await execFile(process.execPath, [join(__dirname, '../ariolos'), '--json', ...args]);
      return JSON.parse(stdout);
    } catch (error) {
      if (error.code !== 3) throw error;
      return JSON.parse(error.stdout);
    }
  };
  const { events, hash } = await cli('events', dir);
  assert.equal(events[0].stream, focus.stream);
  const results = await Promise.all(["c'", "d'"].map(pitch =>
    cli('edit', dir, hash, JSON.stringify({ ...input, pitch }))));
  const [winner, loser] = results[0].hash ? results : results.reverse();
  assert.equal(loser.exit, 3);
  assert.match(loser.error, /changed|locked/i);
  const current = await project.readScore(dir);
  assert.equal(current.hash, winner.hash);
  assert.notEqual(current.hash, hash);
  const history = await project.listHistory(dir);
  assert.equal(history.length, 2);
  assert.equal(await project.readSnapshot(dir, winner.id), current.source);
  await assert.rejects(fs.access(lock), { code: 'ENOENT' });
});

test('invalid, unrenderable or oversized candidates never replace the last valid score', async t => {
  const { session, hash, ready, file } = await setup(t, {
    engrave: (source, opts) => source === piano ? engine.engrave(source, opts) : { pages: [] },
  });
  const initial = await session.historyState();
  await assert.rejects(session.edit(hash, sourceChange('invalid')), e => e.verdict?.errors.length > 0);
  await assert.rejects(session.edit(hash, sourceChange(piano + '\0')), /UTF-8/);
  await assert.rejects(session.edit(hash, sourceChange('a'.repeat(engine.SOURCE_BYTES + 1))), /4 MiB/);
  await assert.rejects(session.edit(hash, input), /No pages/);
  assert.deepEqual(await session.historyState(), initial);
  assert.equal(await fs.readFile(file, 'utf8'), piano);
  assert.equal(ready.length, 1);
});

test('a concurrent write, merge conflict or failed rename preserves the original and cleans up', async t => {
  const started = Promise.withResolvers(), proceed = Promise.withResolvers();
  const { session, dir, hash, file, lock, ready } = await setup(t, {
    async engrave(source, opts) {
      if (source !== piano) { started.resolve(); await proceed.promise; }
      return engine.engrave(source, opts);
    }
  });
  const initial = await session.historyState();
  const edit = session.edit(hash, input);
  await started.promise;
  await assert.rejects(session.restore(initial.current, hash), /in progress/);
  await assert.rejects(session.edit(hash, input), /in progress/);
  // An external atomic save of identical bytes still changes file identity.
  await fs.writeFile(join(dir, '.external'), piano);
  await fs.rename(join(dir, '.external'), file);
  proceed.resolve();
  await assert.rejects(edit, /changed/);
  await fs.writeFile(lock, 'other');
  await assert.rejects(session.edit(hash, input), /write\.lock/);
  assert.equal(await fs.readFile(lock, 'utf8'), 'other');
  await fs.unlink(lock);
  const files = await fs.readdir(dir);
  t.mock.method(fs, 'rename', async () => { throw new Error('forced failure'); });
  await assert.rejects(session.edit(hash, input), /forced failure/);
  assert.deepEqual(await fs.readdir(dir), files);
  await assert.rejects(fs.access(lock), { code: 'ENOENT' });
  assert.deepEqual(await session.historyState(), initial);
  assert.equal(ready.length, 1);
  assert.equal(await fs.readFile(file, 'utf8'), piano);
});

test('project switch aborts preflight, even when both projects contain identical scores', async t => {
  const started = Promise.withResolvers(), proceed = Promise.withResolvers();
  const { session, root, hash, file } = await setup(t, {
    async check(source, opts) {
      if (source !== piano) { started.resolve(); await proceed.promise; }
      return engine.check(source, opts);
    }
  });
  const other = await project.createProject(join(root, 'Other'), piano);
  const edit = session.edit(hash, input);
  await started.promise;
  await session.open(other.directory);
  proceed.resolve();
  await assert.rejects(edit, /abort/i);
  assert.equal(await fs.readFile(file, 'utf8'), piano);
  assert.equal(await fs.readFile(other.path, 'utf8'), piano);
});
