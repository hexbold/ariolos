'use strict';

const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const { join } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');
const { Session } = require('../session.cjs');
const project = require('../project.cjs');

const valid = { parsed: true, errors: [], warnings: [], engravable: true };
const invalid = { ...valid, errors: [{ code: 'L1.bar_length', line: 12, at: 'upper.3', message: 'A bar is incomplete.' }], engravable: false };
const fake = {
  async check(text) { return text === 'invalid' ? invalid : valid; },
  async engrave(text) { return { pages: [{ svg: text, measures: [] }] }; },
  async inspect(text) { return { title: text, bars: 4, parts: [] }; },
  async playback(text) { return { midi: Buffer.from(text), bar_map: { bars: [] } }; },
};

async function waitFor(condition) {
  const end = Date.now() + 5000;
  while (!condition()) {
    if (Date.now() > end) throw new Error('Timed out waiting for a session update.');
    await delay(10);
  }
}

async function setup(t, overrides = {}) {
  const root = await fs.mkdtemp(join(__dirname, '.watch-'));
  const dir = join(root, 'Project');
  const doc = await project.createProject(dir, 'first');
  const events = [];
  const session = new Session((name, data) => events.push({ name, data }), { ...fake, ...overrides });
  const sent = name => events.filter(e => e.name === name).map(e => e.data);
  const wait = async (name, count = 1) => {
    await waitFor(() => sent(name).length >= count);
    await session.historyQueue;
    return sent(name).at(-1);
  };
  t.after(async () => {
    session.close();
    await session.historyQueue;
    await fs.rm(root, { force: true, recursive: true });
  });
  return { root, dir, file: doc.path, session, sent, wait };
}

async function edit({ file, session, sent, wait }, text) {
  const count = sent('ready').length;
  await fs.writeFile(file, text);
  await session.poll(true);
  await wait('ready', count + 1);
}

test('history follows exact snapshot IDs across undo, redo, duplicate scores and manual rescans', async t => {
  const ctx = await setup(t);
  const { dir, file, session, sent, wait } = ctx;
  await session.open(dir);
  await wait('ready');
  await edit(ctx, 'second');
  await edit(ctx, 'first');
  await edit(ctx, 'third');
  const latest = await session.historyState();
  const [third, repeated, second, first] = latest.history.map(entry => entry.id);
  assert.equal(latest.previous, repeated);
  assert.equal(latest.next, null);
  assert.equal(latest.current, third);
  assert.equal(latest.hash, session.document.hash);
  await session.restore(latest.previous, latest.hash);
  const undo = await session.historyState();
  assert.deepEqual(undo, { history: latest.history, previous: second, next: third, current: repeated,
    hash: (await project.readScore(dir)).hash });
  assert.equal((await session.currentScore()).source, 'first');
  assert.equal(sent('pending').at(-1).hash, undo.hash);
  assert.equal(sent('ready').at(-1).summary.title, 'first');
  await session.poll();
  assert.equal(sent('ready').length, 5);
  await session.poll(true);
  await wait('ready', 6);
  assert.deepEqual(await session.historyState(), undo);
  const before = await fs.lstat(file, { bigint: true });
  await session.restore(first, undo.hash);
  assert.equal((await fs.lstat(file, { bigint: true })).ino, before.ino);
  const oldest = await session.historyState();
  assert.deepEqual(oldest, { ...undo, current: first, previous: null, next: second });
  await session.restore(oldest.next, oldest.hash);
  const redo = await session.historyState();
  assert.equal(redo.current, second);
  assert.equal(redo.next, repeated);
  assert.equal(await fs.readFile(file, 'utf8'), 'second');
  await session.restore(third, redo.hash);
  assert.deepEqual(await session.historyState(), latest);
  await session.restore(second, latest.hash);
  await edit(ctx, 'new edit');
  const changed = await session.historyState();
  assert.equal(changed.current, changed.history[0].id);
  assert.equal(changed.previous, third);
  assert.equal(changed.next, null);
  assert.deepEqual(changed.history.slice(1), latest.history);
  await assert.rejects(session.restore(first, latest.hash), /refresh/);
  assert.equal(await fs.readFile(file, 'utf8'), 'new edit');
});

test('invalid, unobserved, missing or unbacked scores never get replaced from history', async t => {
  const { dir, file, session, wait } = await setup(t);
  await session.open(dir);
  await wait('ready');
  const { current, hash, history } = await session.historyState();
  const blocked = { history, previous: null, next: null, current: null, hash: null };
  await fs.writeFile(file, 'invalid');
  assert.deepEqual(await session.historyState(), blocked);
  await assert.rejects(session.restore(current, hash), /changed|valid score/);
  await session.poll();
  await wait('error');
  assert.deepEqual(await session.historyState(), blocked);
  await assert.rejects(session.restore(current, hash), /valid score/);
  assert.equal(await fs.readFile(file, 'utf8'), 'invalid');
  await fs.unlink(file);
  await session.poll();
  assert.deepEqual(await session.historyState(), blocked);
  await assert.rejects(session.restore(current, null), /valid score/);
  await assert.rejects(fs.access(file), { code: 'ENOENT' });
  const copy = await project.restoreCopy(dir, current);
  await fs.rename(copy, file);
  await session.poll();
  await wait('ready', 2);
  await project.clearHistory(dir);
  assert.deepEqual(await session.historyState(), { ...blocked, history: [] });
  await assert.rejects(session.restore(current, hash));
  assert.equal(await fs.readFile(file, 'utf8'), 'first');
});

test('preflight rejects invalid, unrenderable or tampered historical versions before changing the score', async t => {
  const { dir, file, session, sent, wait } = await setup(t, {
    async engrave(text) { return text === 'no pages' ? { pages: [] } : fake.engrave(text); }
  });
  const bad = await project.saveSnapshot(dir, 'invalid');
  const empty = await project.saveSnapshot(dir, 'no pages');
  const edited = await project.saveSnapshot(dir, 'changed');
  await session.open(dir);
  await wait('ready');
  const state = await session.historyState();
  await assert.rejects(session.restore(bad.id, state.hash), /bar_length/);
  await assert.rejects(session.restore(empty.id, state.hash), /No pages/);
  await fs.writeFile(join(dir, '.ariolos/history', edited.id), 'different');
  await assert.rejects(session.restore(edited.id, state.hash), /edited outside/);
  await assert.rejects(session.restore('../score.ly', state.hash), /Invalid snapshot/);
  assert.equal(await fs.readFile(file, 'utf8'), 'first');
  assert.equal(sent('ready').length, 1);
  assert.deepEqual(await session.historyState(), state);
});

test('an edit during preflight wins over restore, and a second restore cannot race the first', async t => {
  const pending = Promise.withResolvers();
  let started;
  const { dir, file, session, wait } = await setup(t, {
    async check(text) {
      if (text === 'older') { started = true; return pending.promise; }
      return valid;
    }
  });
  const older = await project.saveSnapshot(dir, 'older');
  await session.open(dir);
  await wait('ready');
  const state = await session.historyState();
  const result = session.restore(older.id, state.hash);
  await waitFor(() => started);
  await assert.rejects(session.restore(older.id, state.hash), /already in progress/);
  await fs.writeFile(file, 'external');
  pending.resolve(valid);
  await assert.rejects(result, /changed|aborted/);
  assert.equal(await fs.readFile(file, 'utf8'), 'external');
  await session.poll();
  await wait('ready', 2);
  assert.equal((await session.historyState()).previous, state.current);
});

test('polling detects atomic replacement and forced rescans deduplicate history', async t => {
  const { dir, file, session, sent, wait } = await setup(t);
  await session.open(dir);
  await wait('ready');
  await session.poll();
  const temp = join(dir, '.next');
  const { mtime } = await fs.stat(file);
  await fs.writeFile(temp, 'other');
  await fs.utimes(temp, mtime, mtime);
  await fs.rename(temp, file);
  await assert.rejects(session.currentScore(), /changed/);
  const ready = await wait('ready', 2); // exercise the real polling timer
  assert.equal(ready.summary.title, 'other');
  assert.equal(ready.midi.toString(), 'other');
  assert.equal(ready.pages[0].svg, 'other');
  await session.poll();
  assert.equal(sent('pending').length, 2);
  await session.poll(true);
  await wait('ready', 3);
  assert.equal((await project.listHistory(dir)).length, 2);
  assert.equal((await session.currentScore()).source, 'other');
});

test('invalid scores preserve the last valid render and never become snapshots or exports', async t => {
  const { dir, file, session, sent, wait } = await setup(t);
  await session.open(file);
  assert.equal(sent('open')[0].project, true);
  await wait('ready');
  const firstHash = session.state.hash;
  await fs.writeFile(file, 'invalid');
  await session.poll();
  const error = await wait('error');
  assert.match(error.message, /L12.*upper.3.*L1.bar_length/);
  assert.equal(sent('ready').length, 1);
  assert.equal(session.state.hash, firstHash);
  await assert.rejects(session.currentScore(), /valid score/);
  await fs.writeFile(file, 'last');
  await session.poll();
  const ready = await wait('ready', 2);
  assert.equal(ready.summary.title, 'last');
  const snapshots = await project.listHistory(dir);
  assert.equal(snapshots.length, 2);
  assert.equal(await project.readSnapshot(dir, snapshots[0].id), 'last');
  assert.equal(await project.readSnapshot(dir, snapshots[1].id), 'first');
});

test('fast edits cancel stale checks and renders even when a tool resolves out of order', async t => {
  const first = Promise.withResolvers(), second = Promise.withResolvers();
  let checking, engraving;
  const { dir, file, session, sent, wait } = await setup(t, {
    async check(text, { signal }) {
      if (text !== 'first') return valid;
      checking = signal;
      return first.promise;
    },
    async engrave(text, { signal }) {
      if (text === 'second draft') {
        engraving = signal;
        await second.promise;
      }
      return fake.engrave(text);
    },
  });
  await session.open(dir);
  await waitFor(() => checking);
  // The two texts differ in length: file times alone can be too coarse to tell them apart.
  await fs.writeFile(file, 'second draft');
  await session.poll();
  await waitFor(() => engraving);
  assert.equal(checking.aborted, true);
  await fs.writeFile(file, 'latest');
  await session.poll();
  assert.equal(engraving.aborted, true);
  const ready = await wait('ready');
  second.resolve();
  first.resolve(invalid);
  await delay(30);
  assert.equal(ready.summary.title, 'latest');
  assert.equal(sent('error').length, 0);
  assert.equal(sent('ready').length, 1);
  assert.equal((await project.listHistory(dir)).length, 1);
});

test('edits arriving between polls replace stale diagnostics and stale playback before publication', async t => {
  const barrier = Promise.withResolvers();
  let pending;
  const { dir, file, session, sent, wait } = await setup(t, {
    async check(text) {
      if (text === 'first') { pending = true; return barrier.promise; }
      return valid;
    },
    async playback(text) {
      if (text === 'second') await fs.writeFile(file, 'latest');
      return fake.playback(text);
    },
  });
  await session.open(dir);
  await waitFor(() => pending);
  await fs.writeFile(file, 'second');
  barrier.resolve(invalid);
  const ready = await wait('ready');
  assert.equal(ready.summary.title, 'latest');
  assert.equal(ready.midi.toString(), 'latest');
  assert.equal(sent('error').length, 0);
  assert.equal((await project.listHistory(dir)).length, 1);
});

test('a missing score can be restored while open or recovered on reopening by folder or marker', async t => {
  const { dir, file, session, sent, wait } = await setup(t);
  await session.open(dir);
  await wait('ready');
  const [backup] = await project.listHistory(dir);
  await fs.unlink(file);
  await session.poll();
  assert.equal(sent('error').at(-1).missing, true);
  await session.poll();
  assert.equal(sent('error').length, 1);
  await assert.rejects(session.currentScore());
  for (const target of [dir, join(dir, 'Project.ariolos')]) {
    session.close();
    await session.open(target);
    assert.equal(session.document.project, true);
    assert.equal(session.document.hash, null);
    assert.equal((await session.checkedProject()).directory, session.document.directory);
    assert.equal(sent('error').at(-1).missing, true);
  }
  const recovered = await project.restoreCopy(dir, backup.id);
  await fs.rename(recovered, file);
  await session.poll();
  const ready = await wait('ready', 2);
  assert.equal(ready.summary.title, 'first');
  assert.deepEqual(await project.listHistory(dir), [backup]);
  await fs.unlink(file);
  await fs.writeFile(join(dir, '.ariolos/history', backup.id), 'changed');
  await assert.rejects(session.open(dir), { code: 'ENOENT' });
});

test('a disappearing file during rendering can recover with unchanged content', async t => {
  const { dir, file, session, wait } = await setup(t, {
    async engrave(text) {
      if (pending) { pending = false; await fs.unlink(file); }
      return fake.engrave(text);
    },
  });
  let pending = true;
  await session.open(dir);
  const { missing } = await wait('error');
  assert.equal(missing, true);
  await fs.writeFile(file, 'first');
  await session.poll();
  await wait('ready');
  assert.equal((await session.currentScore()).source, 'first');
});

test('standalone files remain independent through edits and bundled templates never write history', async t => {
  const { root, session, sent, wait } = await setup(t);
  const loose = join(root, 'score.ly');
  await fs.writeFile(loose, 'loose');
  await session.open(loose);
  assert.equal(sent('open')[0].project, false);
  await assert.rejects(session.checkedProject(), /project folder/);
  await wait('ready');
  await fs.writeFile(loose, 'edit');
  await session.poll();
  await wait('ready', 2);
  assert.equal((await session.currentScore()).project, false);
  assert.deepEqual(await project.listHistory(root), []);
  await session.open(root);
  await wait('ready', 3);
  assert.equal((await project.listHistory(root)).length, 1);
  const templates = join(__dirname, '../templates');
  for (const [i, selected] of [templates, join(templates, 'score.ly'), join(templates, 'Project.ariolos')].entries()) {
    await session.open(selected);
    await wait('ready', i + 4);
    assert.equal((await session.currentScore()).project, false);
  }
  assert.equal(sent('files').length, 1);
});

test('switches discard older pending reads, and close aborts current work without a late callback', async t => {
  const queued = Promise.withResolvers();
  let active;
  const { root, dir, session, sent, wait } = await setup(t, {
    async inspect(text, opts) {
      if (text === 'third') { active = opts.signal; await queued.promise; }
      return fake.inspect(text);
    },
  });
  const other = await project.createProject(join(root, 'Other'), 'other');
  await Promise.all([session.open(dir), session.open(other.directory)]);
  await wait('ready');
  assert.equal(sent('open').length, 1);
  assert.equal((await session.currentScore()).source, 'other');
  await fs.writeFile(other.path, 'third');
  await session.poll();
  await waitFor(() => active);
  session.close();
  assert.ok(active.aborted);
  queued.resolve();
  await delay(30);
  assert.equal(sent('ready').length, 1);
  assert.equal(sent('error').length, 0);
  assert.equal((await project.listHistory(other.directory)).length, 1);
  assert.equal(session.document, null);
});

test('a replacement folder never receives the previous project history', async t => {
  const { root, dir, session, sent, wait } = await setup(t);
  await session.open(dir);
  await wait('ready');
  const moved = join(root, 'Moved');
  await fs.rename(dir, moved);
  await project.createProject(dir, 'other');
  await session.poll();
  assert.equal(sent('error').at(-1).missing, true);
  await assert.rejects(session.currentScore());
  await assert.rejects(session.checkedProject(), /folder changed/);
  assert.equal((await project.listHistory(moved)).length, 1);
  assert.deepEqual(await project.listHistory(dir), []);
  await session.open(dir);
  await wait('ready', 2);
  assert.equal((await session.currentScore()).source, 'other');
});

test('validation and engraving notices remain distinct and an audio error still allows preview', async t => {
  const checkNotice = { at: 'upper.2', line: 12, code: 'beam', message: 'Check the beam.' };
  const { dir, session, wait } = await setup(t, {
    async check() { return { ...valid, warnings: [checkNotice] }; },
    async engrave(text) {
      return { ...await fake.engrave(text), warnings: [
        { ...checkNotice, line: undefined },
        { code: 'layout.fit', message: 'Select a larger page.' },
        'Sample message'
      ] };
    },
    async playback() { throw new Error('Unsupported MIDI'); }
  });
  await session.open(dir);
  const ready = await wait('ready');
  assert.deepEqual(ready.warnings, ['upper.2 · beam · Check the beam.', 'layout.fit · Select a larger page.', 'Sample message']);
  assert.equal(ready.audioError, 'Unsupported MIDI');
  assert.equal(ready.pages[0].svg, 'first');
  assert.equal(session.valid, true);
});
