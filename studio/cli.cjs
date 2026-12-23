'use strict'

const fs = require('node:fs/promises')
const path = require('node:path')
const project = require('./project.cjs')
const engine = require('./engine.cjs')
const ops = require('./operations.cjs')

const help = [
  'Ariolos Studio · local score tools',
  '',
  'ariolos studio [project]                          Open Studio or a specific project',
  'ariolos new <new-folder> [--template KEY]          Create an empty project or use a template',
  'ariolos check <score>                              Validate Strict LilyPond',
  'ariolos inspect <score>                            List parts and measures',
  'ariolos events <score>                             List editable notes, chords, rests and file hash',
  'ariolos ensemble <score>                           Show instruments, grouping, staves and file hash',
  'ariolos settings <score>                           Show editable score settings and file hash',
  'ariolos edit <project> <hash> <change-json>        Check, engrave and save one edit with history',
  'ariolos preview-edit <project> <hash> <change-json>  Check and engrave without saving',
  'ariolos export <score> --FORMAT [--output path]    Export without overwriting',
  '    --part ID                                      Export one player by ID from ariolos ensemble',
  '    --written bb|a|eb|f|bb8|8va|8vb                Transpose --part to written pitch (PDF or SVG)',
  '    --font emmentaler|bravura                      Music font for PDF and SVG',
  '    --paper a4|a3|a2|b4|letter|legal|tabloid       Paper for PDF and SVG. By default the score decides',
  '    --landscape                                    Turn the pages of PDF and SVG on their side',
  '    --combine                                      Share staves for eligible player pairs in PDF and SVG',
  '    --save-recording                               Archive audio with MIDI and score (WAV/MP3 only)',
  'ariolos import <source> <new-folder>               MIDI, MusicXML or LilyPond',
  'ariolos history <project>                          List saved versions',
  'ariolos restore <project> <id>                     Recover as a new .ly file',
  'ariolos archive <project> [--output path.zip] [--exports] [--performances] [--history]',
  'ariolos docs [project]                            Print the project guide or restore missing guides',
  'ariolos docs --notation | --edit                  Print the notation reference or the edit actions',
  '',
  'Use a directory, Project.ariolos or .ly as <score>. Use . for this directory.',
  'Templates: ' + ops.templates.join(', ') + '. Default: empty.',
  'Formats: ' + [...ops.formats.keys()].join(', ') + ' (also --audio for WAV).',
  'Add --json for machine-readable output. Exit 0 success, 1 invalid score, 2 usage, 3 operation failed.',
].join('\n')

const flags = {
  new: [1, 'template'], check: [1], inspect: [1], export: [1, 'output', 'part', 'written', 'audio', 'save-recording', 'font', 'combine', 'paper', 'landscape', ...ops.formats.keys()],
  import: [2], history: [1], restore: [2], events: [1], ensemble: [1], settings: [1], edit: [3], 'preview-edit': [3],
  archive: [1, 'output', 'exports', 'performances', 'history'],
  studio: [0], docs: [0, 'notation', 'edit'], '--version': [0],
}

function usage(message) {
  throw Object.assign(new Error(message), { code: 'usage' })
}

function parse([cmd, ...args]) {
  if (!Object.hasOwn(flags, cmd)) usage('Unknown command. Run ariolos --help.')
  const [count, ...accepted] = flags[cmd]
  const options = Object.create(null)
  const pos = []
  let literal = false
  for (let i = 0; i < args.length; i++) {
    const s = args[i]
    if (!literal && s === '--') {
      literal = true
      continue
    }
    // An edit command can read its change from standard input.
    if (literal || !s.startsWith('-') || (s === '-' && (cmd === 'edit' || cmd === 'preview-edit'))) {
      pos.push(s)
      continue
    }
    const name = s.startsWith('--') ? s.slice(2) : ''
    if (!accepted.includes(name) || name in options) usage('Unknown or repeated option: ' + s)
    if (name === 'template') {
      if (!ops.templates.includes(args[i+1])) usage('Choose a template from ' + ops.templates.join(', ') + '.')
      options.template = args[++i]
    } else if (name === 'font') {
      if (!['emmentaler', 'bravura'].includes(args[i+1])) usage('Choose --font emmentaler or --font bravura.')
      options.font = args[++i]
    } else if (name === 'paper') {
      if (!engine.PAPERS.includes(args[i+1])) usage('Choose --paper ' + engine.PAPERS.join(', ') + '.')
      options.paper = args[++i]
    } else if (name === 'part') {
      if (!args[i+1] || !/^[a-zA-Z]+$/.test(args[i+1])) usage('Use --part with an ID from ariolos ensemble.')
      options.part = args[++i]
    } else if (name === 'written') {
      if (!require('./renderer/written.js').writtenInterval(args[i+1]))
        usage('Choose --written bb, a, eb, f, bb8, 8va or 8vb.')
      options.written = args[++i]
    } else if (name === 'output') {
      if (!args[i+1] || args[i+1].startsWith('-')) usage('Expected a file after --output.')
      options.output = path.resolve(args[++i])
    } else options[name] = true
  }
  if (pos.some(p => !p) || !(pos.length === count || (['docs', 'studio'].includes(cmd) && pos.length === 1)))
    usage('Wrong number of arguments for ' + cmd + '. Run ariolos --help.')
  if (cmd === 'docs' && Object.keys(options).length + pos.length > 1) usage('Choose a project, --notation or --edit.')
  if (cmd === 'export') {
    const formats = Object.keys(options).filter(k => ops.formats.has(k) || k === 'audio')
    if (formats.length !== 1) usage('Choose one format, for example --pdf.')
    options.format = formats[0] === 'audio' ? 'wav' : formats[0]
    if (options.written && (!options.part || !['pdf','svg'].includes(options.format)))
      usage('Use --written with --part and either --pdf or --svg.')
    if (options.part && (options.combine || options['save-recording']))
      usage('Use --part without --combine or --save-recording.')
    if ((options.font || options.combine || options.paper || options.landscape) && !['pdf','svg'].includes(options.format))
      usage('Use --font, --combine, --paper and --landscape with --pdf or --svg.')
    if (options['save-recording'] && !['wav','mp3'].includes(options.format))
      usage('Use --save-recording with --wav or --mp3.')
  }
  return { cmd, options, pos }
}

// Untrusted titles, parser diagnostics and paths can contain terminal control
// characters. Preserve the original strings only in escaped JSON.
const plain = text => String(text).replace(/[\x00-\x09\x0b-\x1f\x7f-\x9f]/g, ' ')

function describeNote(note) {
  if (typeof note === 'string') return note
  const bars = note.bars?.length ? 'bars ' + note.bars.slice(0, 5).join(', ') + (note.bars.length > 5 ? '…' : '') : null
  return [note.code, note.at, note.message || note.what, bars, note.count > 1 ? '×' + note.count : null].filter(Boolean).join(' · ')
}

// Recover from the folder even if score.ly is damaged or missing.
async function historyFolder(input) {
  if ((await fs.lstat(input)).isDirectory()) return input
  const score = await project.readScore(input)
  if (!score.project) usage('Choose a project folder to access its history.')
  return score.directory
}

function errorMessage(error) {
  if (error.code === 'EEXIST') return 'Already exists. Choose a new name. ' + (error.path || error.message)
  if (error.code === 'ENOENT') return 'File or folder not found: ' + (error.path || error.message)
  if (error.code === 'ENOSPC') return 'The disk is full. Free some space before retrying.'
  if (error.code === 'invalid_score' && error.details) return ops.problem(error.details)
  return error.message
}

module.exports = async function run(argv) {
  // Honour the end-of-options marker even for filenames such as "--help".
  const end = argv.includes('--') ? argv.indexOf('--') : argv.length
  const switches = argv.slice(0, end)
  const json = switches.includes('--json')
  const output = (object, text) => console.log(json ? JSON.stringify(object) : plain(text))
  try {
    if (json && switches.indexOf('--json') !== switches.lastIndexOf('--json')) usage('Repeated option: --json')
    const args = argv.filter((s, i) => i >= end || s !== '--json')
    if (!args.length || switches.includes('--help') || switches.includes('-h') || args[0] === 'help') {
      output({ help }, help)
      return 0
    }

    const { cmd, options, pos } = parse(args)
    const input = pos.length ? path.resolve(pos[0]) : null
    if (cmd === '--version') {
      const { version } = require('./package.json')
      output({ version }, version)
    } else if (cmd === 'studio') {
      await require('./launch.cjs').openStudio(input)
      if (json) output({ launched: true, project: input })
    } else if (cmd === 'docs' && !input) {
      const file = options.notation ? '../docs/notation.md' : options.edit ? '../docs/editing.md' : 'templates/ARIOLOS.md'
      const manual = await fs.readFile(path.join(__dirname, file), 'utf8')
      output({ manual }, manual)
    } else if (cmd === 'new' || cmd === 'import') {
      const folder = cmd === 'new' ? input : path.resolve(pos[1])
      const { source, warnings = [], report = [] } = cmd === 'new'
        ? { source: await ops.starter(folder, options.template) }
        : await ops.prepareImport(input)
      const score = await project.createProject(folder, source)
      output({ path: score.path, warnings, report }, score.path)
      if (!json) {
        const notes = [...warnings, ...report]
        for (const note of notes.slice(0, 20)) console.error(plain('Import · ' + describeNote(note)))
        if (notes.length > 20) console.error('Further notes: ' + (notes.length - 20) + '. Use --json for the complete report.')
      }
    } else if (cmd === 'history' || cmd === 'restore') {
      const dir = await historyFolder(input)
      if (cmd === 'history') {
        const versions = await project.listHistory(dir)
        output({ versions }, versions.map(v => v.time + '  ' + v.id).join('\n') || 'No snapshots yet.')
      } else {
        const file = await project.restoreCopy(dir, pos[1])
        output({ path: file }, file)
      }
    } else {
      const score = await project.readScore(input)
      if (cmd === 'check') {
        const verdict = await engine.check(score.source)
        const valid = verdict.parsed && verdict.engravable && !verdict.errors.length
        const lines = [valid ? 'OK  ' + score.path : ops.problem(verdict),
          ...verdict.warnings.map(note => 'Warning · ' + describeNote(note))]
        output({ ...verdict, valid, path: score.path }, lines.join('\n'))
        return valid ? 0 : 1
      }
      if (cmd === 'ensemble') {
        await engine.inspect(score.source)
        const parts = await require('./ensemble.cjs').readEnsemble(score.source)
        const { instrumentCatalog: catalog } = require('./renderer/instrument-catalog.js')
        output({ path: score.path, hash: score.hash, parts, catalog }, [score.hash, ...parts.map(p =>
          (p.join ? '  + ' : '') + p.id + '  ' + (p.name || p.sound || 'Drums') + '  ' + p.streams.join(', '))].join('\n'))
      } else if (cmd === 'settings') {
        const settings = await engine.accept(score.source, () =>
          require('./score-settings.cjs').readSettings(score.source))
        output({ path: score.path, hash: score.hash, settings }, [score.hash, JSON.stringify(settings)].join('\n'))
      } else if (cmd === 'events') {
        const events = await engine.accept(score.source, () => require('./edit.cjs').listEvents(score.source))
        output({ path: score.path, hash: score.hash, events }, [
          score.hash, ...events.map(e => e.stream + '.' + e.bar + ':' + e.index + '  ' +
            ((e.drums ?? e.pitches).join(' ') || 'r') + '  ' + e.duration)
        ].join('\n'))
      } else if (cmd === 'edit' || cmd === 'preview-edit') {
        if (!score.project || !/^[0-9a-f]{64}$/.test(pos[1])) usage('Use a project and the hash from ariolos events.')
        let change
        const text = pos[2] === '-' ? await require('node:stream/consumers').text(process.stdin) : pos[2]
        try { change = JSON.parse(text.replace(/^\uFEFF/, '')) } catch { usage('Expected one JSON edit object.') }
        if (!change || typeof change.action !== 'string') usage('Expected an edit with an action.')
        if (cmd === 'preview-edit') {
          if (score.hash !== pos[1]) throw new Error('The score changed. Refresh before editing.')
          const result = await require('./session.cjs').previewEdit(score.source, change)
          output({ path: score.path, hash: score.hash, ...result }, result.source)
        } else {
          const result = await require('./session.cjs').applyEdit(score.directory, pos[1], change)
          output({ path: score.path, ...result }, result.hash + '  ' + score.path)
        }
      } else if (cmd === 'inspect') {
        const info = await engine.inspect(score.source)
        const parts = info.parts.map((p, i) => (i + 1) + '. ' + (p.name || p.instrument || 'Part') + '  ' + (p.streams || []).join(', '))
        output({ ...info, path: score.path }, [info.title || score.path, info.bars + (info.bars === 1 ? ' bar' : ' bars'), ...parts].join('\n'))
      } else if (cmd === 'export') {
        const saveTake = options['save-recording'] === true
        if (saveTake && !score.project) usage('Choose a project folder for --save-recording.')
        const result = await ops.exportFile(score, options.format, options.output, {
          saveTake, font: options.font, combine: options.combine, paper: options.paper, landscape: options.landscape, part: options.part, written: options.written,
        })
        output({ ...result, format: options.format }, [result.path, result.recording].filter(Boolean).join('\n'))
      } else {
        if (!score.project) usage('Choose a project folder containing score.ly.')
        if (cmd === 'archive') {
          const file = await project.archiveProject(score.directory, options.output, options)
          output({ path: file }, file)
        } else if (cmd === 'docs') {
          const files = await project.restoreDocs(score.directory)
          output({ files }, files.join('\n') || 'Guides already present.')
        }
      }
    }
    return 0
  } catch (error) {
    const status = error.code === 'usage' ? 2 : error.verdict || error.code === 'invalid_score' ? 1 : 3
    const message = (error.savedExport ? 'Exported ' + error.savedExport + '. Archive failed. ' : '') + errorMessage(error)
    if (json) console.log(JSON.stringify({ error: message, code: error.code || (error.verdict ? 'invalid_score' : 'operation_failed'), exit: status, details: error.details || error.verdict }))
    else console.error(plain('ariolos: ' + message))
    return status
  }
}
