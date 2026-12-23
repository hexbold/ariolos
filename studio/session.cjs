'use strict';

const fs = require('node:fs/promises');
const path = require('node:path');
const project = require('./project.cjs');
const engine = require('./engine.cjs');
const { problem, validate } = require('./operations.cjs');

const MARKER = 'Project.ariolos';
const MISSING = 'score.ly is missing. Open History to recover a copy, then save it as score.ly.';

function warningText(item) {
  if (typeof item === 'string') return item;
  return [item.at || (item.line && 'L' + item.line), item.code, item.message || item.what]
    .filter(Boolean).join(' · ');
}

async function ensureFolder(dir, expected) {
  if (await project.folderIdentity(dir) !== expected) throw new Error('The folder changed. Please reopen it.');
}

// A missing score may be recoverable. Only show history for an explicit folder
// or a valid launcher, and verify that at least one actual snapshot still exists.
async function openDocument(input) {
  const selected = path.resolve(input);
  const folder = (await fs.lstat(selected)).isDirectory();
  const marker = !folder && path.basename(selected) === MARKER;
  const dir = await fs.realpath(folder ? selected : path.dirname(selected));
  const root = await project.folderIdentity(dir);
  const bundled = root === await project.folderIdentity(path.join(__dirname, 'templates'));
  let doc;
  try {
    doc = await project.readScore(selected);
  } catch (error) {
    if (error.code !== 'ENOENT' || bundled || !(folder || marker)
        || error.path !== path.join(dir, 'score.ly')) throw error;
    const history = await project.listHistory(dir);
    for (const { id } of history.slice(0, 50)) {
      try {
        await project.readSnapshot(dir, id);
        doc = { path: error.path, directory: dir, project: true, source: '', hash: null };
        break;
      } catch (e) {
        if (!['ENOENT', 'EDITED_SNAPSHOT'].includes(e.code)) throw e;
      }
    }
    if (!doc) throw error;
  }
  // An arbitrary .ly selection must not create history just because its file
  // happens to be named score.ly. A valid sibling marker opts the folder in.
  if (bundled) doc.project = false;
  else if (doc.project && !folder && !marker) {
    try { await project.readScore(path.join(dir, MARKER)); }
    catch { doc.project = false; }
  }
  await ensureFolder(doc.directory, root);
  return { doc, root };
}

async function propose(source, change, signal) {
  signal.throwIfAborted();
  if (!change || typeof change.action !== 'string') throw new Error('Expected an edit action.');
  try {
    return await proposeEdit(source, change, signal);
  } catch (error) {
    // Only a refused edit pays for this second reading.
    if (error?.code !== 'unsupported_edit' || !source.includes('\\change')) throw error;
    const { model } = await require('./edit.cjs').parse(source, signal);
    throw require('./staff-changes.cjs').explainRefusal(error, model, change);
  }
}

async function proposeEdit(source, change, signal) {
  if (change.written !== undefined)
    return require('./written-edit.cjs').editWritten(source, change, signal);
  if (change.action === 'source') {
    if (typeof change.source !== 'string' || !change.source.isWellFormed() || change.source.includes('\0'))
      throw new Error('Expected UTF-8 score text.');
    if (Buffer.byteLength(change.source) > engine.SOURCE_BYTES) throw new Error('The score exceeds 4 MiB.');
    return { source: change.source, focus: null };
  }
  if (change.action === 'append') return require('./append-bar.cjs').appendBar(source, change, { signal });
  if (change.action === 'bars') return require('./append-bar.cjs').editBarBlock(source, change, { signal });
  if (['insertBar', 'duplicateBar', 'removeBar'].includes(change.action))
    return require('./append-bar.cjs').editBars(source, change, { signal });
  if (change.action === 'ensemble') return require('./ensemble.cjs').editEnsemble(source, change, { signal });
  if (change.action === 'settings') return require('./score-settings.cjs').editSettings(source, change, { signal });
  return require('./edit.cjs').editScore(source, change, { signal });
}

// Parsing a candidate is insufficient. CLI and Studio require the same gate
// and a successful layout before they may publish an edit to disk. The gate, the
// engraver and any other work on the text run side by side. Nothing of it is
// used unless the gate accepts the score, and a refusal stops the rest.
async function preflight(source, signal, tools, others = () => []) {
  const group = new AbortController();
  const opts = { signal: AbortSignal.any([signal, group.signal]), verified: true };
  const gate = (async () => {
    const result = await tools.check(source, { signal });
    if (!result.parsed || result.errors.length || !result.engravable)
      throw Object.assign(new Error(problem(result)), { verdict: result });
    return result;
  })();
  const engraving = (async () => {
    const layout = await tools.engrave(source, opts);
    if (!layout.pages?.length) throw new Error('No pages returned.');
    return layout;
  })();
  for (const job of [gate, engraving]) job.catch(error => group.abort(error));
  const [result, layout, ...rest] = await Promise.allSettled([gate, engraving, ...others(opts)]);
  signal.throwIfAborted();
  for (const { reason } of [result, layout]) if (reason) throw reason;
  return { result: result.value, layout: layout.value, rest };
}

// A preview never publishes a render, mutates the history, or reserves a write.
// Apply uses the original hash and repeats the checks on the live file.
async function previewEdit(source, change, { signal = new AbortController().signal, pages = false } = {}) {
  const candidate = await propose(source, change, signal);
  const { layout } = await preflight(candidate.source, signal, engine);
  if (!pages) return candidate;
  if (change.action === 'copyDynamics' && candidate.source === source)
    throw new Error('All dynamics are already present on the destination staff.');
  return { focus: candidate.focus, summary: candidate.summary,
    ...(candidate.voiceRanges ? { voiceRanges: candidate.voiceRanges } : {}),
    ...(candidate.selectionEnd ? { selectionEnd: candidate.selectionEnd } : {}),
    ...(candidate.clipboard ? { clipboard: candidate.clipboard } : {}),
    pages: layout.pages.map(({ svg, measures, anchors }) => ({ svg, measures, anchors })) };
}

// CLI edits require a marker. Never infer write permission from the basename
// of a standalone .ly file, or expose the bundled example to editing.
async function applyEdit(dir, expectedHash, change, { signal = new AbortController().signal } = {}) {
  signal.throwIfAborted();
  const { doc, root } = await openDocument(path.join(dir, MARKER));
  if (!doc.project || doc.directory !== await fs.realpath(dir)) throw new Error('Open an editable project folder.');
  if (!expectedHash || expectedHash !== doc.hash) throw new Error('The score changed. Refresh before editing.');
  const file = await fs.lstat(doc.path, { bigint: true });
  const [current, proposal] = await Promise.allSettled([
    validate(doc.source, { signal }), propose(doc.source, change, signal)]);
  for (const { reason } of [current, proposal]) if (reason) throw reason;
  const { source, focus, selectionEnd, clipboard } = proposal.value;
  await preflight(source, signal, engine);
  const saved = await project.commitEdit(doc.directory, doc.source, source, {
    file, root, hash: expectedHash, signal, marker: true,
  });
  return { ...saved, focus, ...(selectionEnd ? { selectionEnd } : {}), ...(clipboard ? { clipboard } : {}) };
}

const readEvents = source => require('./edit.cjs').listEvents(source, { sourceSpans: true });

// One generation per observed change. Never mix audio, pages and labels from different reads.
class Session {
  constructor(send, tools = { ...engine, events: readEvents }) {
    this.send = send;
    this.tools = tools;
    this.revision = 0;
    this.document = null;
    this.historyQueue = Promise.resolve();
    this.redoPath = new Map();
  }

  async open(input) {
    const opening = this.opening = Symbol();
    let next;
    try { next = await openDocument(input); }
    catch (e) {
      if (this.opening === opening) throw e;
      return;
    }
    if (this.opening !== opening) return;
    const { doc, root } = next;
    this.close();
    this.root = root;
    this.document = doc;
    this.send('open', { path: doc.path, directory: doc.directory, project: doc.project });
    this.timer = setInterval(() => this.poll(), 250);
    this.timer.unref();
    if (doc.hash === null) this.unavailable(new Error(MISSING));
    else void this.refresh(doc);
  }

  close() {
    clearInterval(this.timer);
    this.redoPath.clear();
    this.revision++;
    this.cancel?.abort();
    this.opening = this.reading = this.document = this.state = null;
    this.replacing = this.writing = null;
    this.stamp = this.missing = null;
    this.valid = false;
    this.readTime = 0;
    this.listed = null;
  }

  unavailable(error) {
    const message = error.code === 'ENOENT' && this.document?.project ? MISSING : error.message;
    if (this.missing === message) return;
    this.revision++;
    this.cancel?.abort();
    this.valid = false;
    this.missing = message;
    this.send('error', { message, missing: true });
  }

  async read(doc) {
    const root = this.root;
    const current = await project.readScore(doc.path);
    if (current.path !== doc.path) throw new Error('Project path changed. Please reopen the folder.');
    await ensureFolder(doc.directory, root);
    current.project = doc.project;
    return current;
  }

  async poll(force = false) {
    if (!this.document || this.writing || (this.reading && !force)) return;
    const token = this.reading = Symbol();
    const before = this.document;
    try {
      // Detect rename-based editor saves, even with unchanged size and mtime.
      const s = await fs.lstat(before.path, { bigint: true });
      const stamp = [s.dev, s.ino, s.size, s.mtimeNs, s.ctimeNs].join('/');
      if (!force && stamp === this.stamp && Date.now() - this.readTime < 15000 && !this.missing) return;
      const doc = await this.read(before);
      if (this.document !== before || this.reading !== token) return;
      this.stamp = stamp;
      this.readTime = Date.now();
      if (force || this.missing || doc.hash !== before.hash) void this.refresh(doc);
    } catch (e) {
      if (this.document === before && this.reading === token) this.unavailable(e);
    } finally {
      if (this.reading === token) this.reading = null;
    }
  }

  // The window asks for the events of each new revision. List them while the
  // engraver works, and once per text.
  events(source) {
    if (this.listed?.source !== source) {
      const list = this.tools.events ? this.tools.events(source) : readEvents(source);
      const listed = this.listed = { source, list };
      list.catch(() => { if (this.listed === listed) this.listed = null; });
    }
    return this.listed.list;
  }

  async render(source, signal, sounding = source) {
    const { result, layout, rest: [play, details] } = await preflight(source, signal, this.tools, opts => [
      this.tools.playback(sounding, sounding === source ? opts : { signal: opts.signal }), this.tools.inspect(source, opts),
    ]);
    const diagnostics = [...(result.warnings || []), ...(layout.warnings || [])];
    const warnings = [...new Set(diagnostics.map(warningText).filter(Boolean))];
    if (details.reason) warnings.push(details.reason.message);
    return {
      pages: layout.pages.map(({ svg, width_mm, height_mm, measures, anchors }) =>
        ({ svg, width_mm, height_mm, measures, anchors })),
      summary: details.value || { bars: 0, parts: [], title: '' },
      warnings, midi: play.value?.midi, barMap: play.value?.bar_map, audioError: play.reason?.message
    };
  }

  // The engraving uses local line and column numbers. Source navigation
  // and commands always address the full document of the same revision.
  async partView(file, hash, id, written = '') {
    const doc = await this.currentScore();
    if (doc.path !== file || !hash || doc.hash !== hash) throw new Error('The score changed.');
    const signal = this.cancel.signal;
    const { source: sounding, part, transfers } = await require('./ensemble.cjs').projectPart(doc.source, id, { signal });
    const canWrite = part.kind === 'staff' && part.streams.length === 1;
    const source = written === '' ? sounding :
      await require('./written-part.cjs').writtenPart(sounding, written, { signal });
    const { listEvents } = require('./edit.cjs');
    const [render, events, full] = await Promise.all([
      this.render(source, signal, sounding),
      doc.project ? listEvents(source, { signal }) : [],
      doc.project ? this.events(doc.source) : [],
    ]);
    if (render.summary.parts.length !== 1) throw new Error('Cannot display this part.');
    const key = e => [e.stream, e.bar, e.index].join(':');
    const lines = new Map(full.filter(e => part.streams.includes(e.stream)).map(e => [key(e), e]));
    for (const event of events) {
      const original = lines.get(key(event));
      if (!Number.isSafeInteger(original?.line) || original.pitches.length !== event.pitches.length ||
          original.drums?.length !== event.drums?.length || original.voice !== event.voice ||
          original.onset !== event.onset || original.duration !== event.duration)
        throw new Error('Cannot locate this part in the score.');
      event.sourceLine = original.line;
      event.sourceSpan = original.sourceSpan;
      // Omitting another part can remove restrictions (e.g. lyrics) from
      // the local parser model. Only offer edits valid in the full score.
      if (original.tempo) event.tempo = original.tempo;
      else delete event.tempo;
      const copy = transfers?.get(event.beatTempo?.anchor);
      if (copy) {
        if (copy.stream !== event.stream || copy.index !== event.index || copy.owner.bar !== event.bar ||
            original.beatTempo?.explicit) throw new Error('Cannot locate this part in the score.');
        event.beatTempo = { ...event.beatTempo, readOnly: true, owner: copy.owner, sourceSpan: copy.sourceSpan };
        transfers.delete(event.beatTempo.anchor);
      } else if (original.beatTempo) event.beatTempo = original.beatTempo;
      else delete event.beatTempo;
      if (written) event.sounding = original.pitches;
    }
    if (doc.project && transfers?.size) throw new Error('Cannot locate this part in the score.');
    signal.throwIfAborted();
    if (doc !== await this.currentScore()) throw new Error('The score changed.');
    return { ...render, events, partId: part.id, hash, canWrite, written };
  }

  async refresh(doc, saved = null) {
    const revision = ++this.revision;
    this.cancel?.abort();
    const controller = this.cancel = new AbortController();
    this.document = doc;
    this.valid = false;
    this.missing = null;
    this.send('pending', { hash: doc.hash });

    let render, failure;
    if (doc.project && this.tools.events) void this.events(doc.source).catch(() => {});
    try { render = saved?.render || await this.render(doc.source, controller.signal); }
    catch (e) { failure = e; }
    if (revision !== this.revision) return;

    // Check both successes and diagnostics. An editor may have replaced the
    // file while the engine worked, before the next timer tick.
    let current;
    try { current = await this.read(doc); }
    catch (e) {
      if (revision === this.revision) this.unavailable(e);
      return;
    }
    if (revision !== this.revision) return;
    if (current.hash !== doc.hash) {
      void this.refresh(current);
      return;
    }
    if (failure) {
      this.send('error', { message: failure.message });
      return;
    }
    this.valid = true;
    const cursor = saved?.id || (doc.hash === this.state?.hash ? this.state.id : null);
    this.state = { hash: doc.hash, id: cursor };
    if (doc.project && !saved) {
      const root = this.root;
      this.historyQueue = this.historyQueue.then(async () => {
        await ensureFolder(doc.directory, root);
        const snapshot = await project.saveSnapshot(doc.directory, doc.source, cursor);
        if (revision === this.revision) {
          this.state.id = snapshot.id;
          this.send('files', {});
        }
      }).catch(e => {
        if (revision === this.revision) this.send('notice', { message: e.message });
      });
    }
    this.send('ready', {
      ...render, hash: doc.hash, ...(doc.project && { source: doc.source }), editFocus: saved?.focus ?? null,
    });
    if (saved) this.send('files', {});
  }

  async historyState() {
    const state = { history: [], previous: null, next: null, current: null, hash: null };
    if (!this.document?.project) return state;
    const doc = await this.checkedProject();
    const root = this.root;
    await this.historyQueue;
    const history = await project.listHistory(doc.directory);
    await ensureFolder(doc.directory, root);
    if (doc !== this.document) return state;
    state.history = history;
    const index = history.findIndex(item => item.id === this.state?.id);
    // Missing or unverified scores allow recovery as a separate copy only.
    if (index < 0 || !this.valid) return state;
    try { await this.currentScore(); }
    catch { return state; }
    state.current = history[index].id;
    const steps = project.historySteps(history, index, this.redoPath.get(state.current));
    state.previous = steps.previous;
    state.next = steps.next;
    state.hash = doc.hash;
    return state;
  }

  async restore(id, expectedHash) {
    await this.replace(expectedHash, { id });
  }

  async edit(expectedHash, change) {
    return this.replace(expectedHash, { change });
  }

  async replace(expectedHash, request) {
    if (this.replacing) throw new Error('A score update is already in progress.');
    const job = this.replacing = Symbol();
    const edit = Object.hasOwn(request, 'change');
    try {
      const doc = await this.checkedProject();
      if (this.replacing !== job || !this.valid || !expectedHash || expectedHash !== doc.hash)
        throw new Error('Wait for a valid score and refresh before saving.');
      const signal = this.cancel.signal;
      const file = await fs.lstat(doc.path, { bigint: true });
      await this.historyQueue;
      await this.currentScore();
      signal.throwIfAborted();
      const current = this.state.id;
      if (!edit && !current) throw new Error('A snapshot of the current score is required before restoring.');
      const { source, focus, clipboard, selectionEnd } = edit ? await propose(doc.source, request.change, signal)
        : { source: await project.readSnapshot(doc.directory, request.id), focus: null };
      signal.throwIfAborted();
      if (this.tools.events) void this.events(source).catch(() => {});
      const render = await this.render(source, signal);
      signal.throwIfAborted();

      // Poll normally while preflighting. During atomic replacement, invalidate
      // any in-flight read so the watcher won't treat our write as another edit.
      this.reading = null;
      this.writing = job;
      const expected = { root: this.root, file, current, hash: expectedHash, signal };
      const saved = edit ? await project.commitEdit(doc.directory, doc.source, source, expected)
        : { id: request.id, hash: await project.restoreSnapshot(doc.directory, request.id, source, expected) };
      signal.throwIfAborted();
      // Remember the path back to a manually reopened branch too. A
      // preference is only used when the snapshot really is a child.
      if (current && saved.id && current !== saved.id) {
        const [parent, child] = saved.id < current ? [saved.id, current] : [current, saved.id];
        this.redoPath.set(parent, child);
        if (this.redoPath.size > 50) this.redoPath.delete(this.redoPath.keys().next().value);
      }
      await this.refresh({ ...doc, hash: saved.hash, source }, { id: saved.id, render, focus });
      return { ...saved, focus, ...(clipboard ? { clipboard } : {}), ...(selectionEnd ? { selectionEnd } : {}) };
    } finally {
      if (this.replacing === job) {
        this.replacing = this.writing = null;
        this.stamp = null;
      }
    }
  }

  async currentScore() {
    const doc = this.document;
    if (!this.valid || !doc) throw new Error('Wait for a valid score.');
    const current = await this.read(doc);
    if (doc !== this.document || !this.valid || current.hash !== doc.hash)
      throw new Error('The score changed. Please wait for the updated preview.');
    return doc;
  }

  // History may be the only way to recover a missing score. Check the
  // selected directory itself before actions that don't require a valid score.
  async checkedProject() {
    const doc = this.document;
    const root = this.root;
    if (!doc?.project) throw new Error('Open a project folder first.');
    await ensureFolder(doc.directory, root);
    if (this.root !== root || !this.document?.project || this.document.path !== doc.path)
      throw new Error('The active project changed. Please try again.');
    return this.document;
  }
}

module.exports = { Session, applyEdit, previewEdit };
