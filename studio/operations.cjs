'use strict';
const fs = require('node:fs/promises');
const path = require('node:path');
const {isUtf8} = require('node:buffer');
const project = require('./project.cjs');
const engine = require('./engine.cjs');
const {templates, emptyScore} = require('./templates.cjs');
const formats = new Map(Object.entries({
  pdf:'pdf', svg:'svg', midi:'mid', musicxml:'musicxml', mscz:'mscz', wav:'wav', mp3:'mp3'
}));

function problem(verdict) {
  return (verdict.errors || []).map(e => [
    e.line ? 'L' + e.line : '', e.at, e.code, e.message || e.what,
  ].filter(Boolean).join(' · ')).join('\n') || 'The score cannot be engraved.';
}

async function validate(source, opts) {
  const result = await engine.check(source, opts);
  if (!result.parsed || result.errors.length || !result.engravable) {
    throw Object.assign(new Error(problem(result)), {verdict:result});
  }
  return result;
}

async function starter(folder, key='empty') {
  if (!templates.includes(key)) throw new Error('Choose a template from ' + templates.join(', ') + '.');
  const raw = path.basename(folder).normalize('NFC').replace(/["\\\u0000-\u001f]/g,' ');
  const title = Array.from(raw).slice(0,120).join('').trim() || 'Untitled';
  let source;
  if (key === 'example') {
    source = await fs.readFile(path.join(__dirname,'templates','score.ly'),'utf8');
    source = source.replace('title = "Piano"', () => 'title = "'+title+'"');
  } else source = emptyScore(key, title);
  await validate(source);
  return source;
}

async function prepareImport(input) {
  const format = new Map([['.mid','midi'],['.midi','midi'],['.xml','musicxml'],['.musicxml','musicxml'],
    ['.mxl','musicxml'],['.ly','ly']]).get(path.extname(input).toLowerCase());
  if (!format) throw new Error('Choose a MIDI, MusicXML or LilyPond file.');
  const info = await fs.lstat(input);
  const limit = format==='ly' ? engine.SOURCE_BYTES : engine.IMPORT_BYTES;
  if (!info.isFile() || info.size > limit)
    throw new Error('Choose a regular file up to '+(limit/1024/1024)+' MiB.');
  const flags = fs.constants.O_RDONLY | (fs.constants.O_NOFOLLOW || 0) | (fs.constants.O_NONBLOCK || 0);
  const file = await fs.open(input,flags);
  const unchanged = stat => {
    if (stat.dev !== info.dev || stat.ino !== info.ino || !stat.isFile() || info.size !== stat.size
      || info.mtimeMs !== stat.mtimeMs || info.ctimeMs !== stat.ctimeMs)
      throw new Error('File changed during import. Please retry.');
  };
  let bytes;
  try {
    const stat = await file.stat();
    unchanged(stat);
    bytes = Buffer.alloc(stat.size);
    let offset = 0;
    while (offset < stat.size) {
      const {bytesRead} = await file.read(bytes,offset,stat.size-offset,offset);
      if (!bytesRead) throw new Error('File changed during import.');
      offset += bytesRead;
    }
    unchanged(await fs.lstat(input));
  } finally { await file.close(); }
  if (format==='ly') {
    if (!isUtf8(bytes) || bytes.includes(0)) throw new Error('Choose a UTF-8 LilyPond source file.');
    const source = bytes.toString('utf8');
    const v = await engine.check(source);
    if (v.parsed && v.engravable && !v.errors.length) return {source, warnings:v.warnings, report:[]};
  }
  return engine.importScoreDetailed(bytes,format);
}

function exportName(score,format,part,written) {
  if (!formats.has(format)) throw new Error('Unknown export format.');
  let tuning = [];
  if (written !== undefined) {
    const {writtenInterval,writtenLabel} = require('./renderer/written.js');
    if (!part || !['pdf','svg'].includes(format)) throw new Error('Written pitch requires a part and PDF or SVG.');
    if (typeof written !== 'string' || !writtenInterval(written)) throw new Error('Choose a supported written pitch.');
    tuning = Array.from(' - ' + writtenLabel(written,false));
  }
  const title = score.project ? path.basename(score.directory) : path.parse(score.path).name;
  const clean = text => text.replace(/[\\/:*?"<>|\p{Cc}\p{Bidi_Control}]/gu,'_').replace(/^\.+/,'');
  // Keep the part visible even when the project title alone fills the name.
  // Reserve room for the extension and the collision suffix on UTF-8 volumes.
  const label = part ? clean((part.name || '').trim()).trim() || part.id : '';
  const suffix = part ? Array.from(' - ' + label).slice(0,43-tuning.length).concat(tuning) : [];
  const stem = Array.from(clean(title)).slice(0,60-suffix.length).join('') || 'Score';
  return stem + suffix.join('') + '.' + formats.get(format);
}

// The text an export or its preview draws: the score, or one part of it.
async function exportSource(score, opts) {
  let part, source = score.source;
  if (opts?.part !== undefined) {
    if (typeof opts.part !== 'string' || !/^[a-zA-Z]+$/.test(opts.part))
      throw new Error('Choose a part ID from ariolos ensemble.');
    if (opts.combine || opts.saveTake)
      throw new Error('Part exports cannot combine staves or save a recording.');
    ({source,part} = await require('./ensemble.cjs').projectPart(source,opts.part,{signal:opts.signal}));
  }
  if (opts?.written !== undefined) {
    exportName(score,'pdf',part,opts.written);
    source = await require('./written-part.cjs').writtenPart(source,opts.written,{signal:opts.signal});
  }
  return {source,part};
}

async function printPreview(score, opts) {
  const {source} = await exportSource(score,opts);
  return engine.printPages(source,opts);
}

async function exportFile(score, format, destination, opts) {
  const written = opts?.written;
  if (written !== undefined && !['pdf','svg'].includes(format)) throw new Error('Written pitch requires a part and PDF or SVG.');
  if ((opts?.paper !== undefined || opts?.landscape) && !['pdf','svg'].includes(format)) throw new Error('Paper needs PDF or SVG.');
  const {source,part} = await exportSource(score,opts);
  const name = exportName(score,format,part,written);
  const take = opts?.saveTake && score.project && ['wav','mp3'].includes(format)
    ? await engine.renderTake(source,format,opts) : null;
  const data = take ? take.audio : await engine.exportScore(source,format,opts);
  if (!data?.length) throw new Error('The engine returned an empty export.');
  const current = await project.readScore(score.path);
  opts?.signal?.throwIfAborted();
  if (current.hash !== score.hash) throw new Error('The score changed during export. Please try again.');
  const output = await (destination ? project.writeNew(destination,data) : project.writeExport(score.directory,name,data));
  let recording;
  if (take) {
    try { recording=await project.savePerformance(score.directory,score.source,take.midi,take.audio,format); }
    catch (error) {
      // The requested export already exists. Report the partial success so
      // callers never retry the export just to locate the audio file.
      throw Object.assign(new Error(error.message), {savedExport:output});
    }
  }
  return {path:output,recording,...(part && {part:part.id}),...(written && {written})};
}

module.exports={formats,templates,problem,validate,starter,prepareImport,exportName,exportFile,printPreview};
