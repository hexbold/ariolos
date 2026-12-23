'use strict'

const path = require('node:path')
const esbuild = require('esbuild')
const root = path.resolve(__dirname, '..')
const options = { charset: 'utf8', target: 'esnext', sourcemap: false, legalComments: 'external' }

// Reject build-machine paths and source map references in a packaged file.
function checked(file, code, legal) {
  if (legal) throw new Error('Review embedded license notice in ' + file)
  if (/\/(?:Users|home|(?:private\/)?var\/folders)\//i.test(code.replace(/\\+/g, '/')) ||
      /source(?:Mapping)?URL\s*=/.test(code))
    throw new Error('Private path or source reference in ' + file)
  return Buffer.from(code)
}

// Ship only entry points and their imported modules. Do not copy entire source
// directories, development dependencies or maps.
function bundle(entry) {
  const renderer = entry === 'renderer/app.js'
  if (!renderer && !['main.cjs', 'preload.cjs', 'cli.cjs', 'linux-sandbox.cjs'].includes(entry)) throw Error('Unknown entry point')
  const result = esbuild.buildSync({
    ...options, absWorkingDir: root, entryPoints: [entry],
    bundle: true, metafile: true,
    format: renderer ? 'esm' : 'cjs', platform: renderer ? 'browser' : 'node',
    external: renderer ? [] : ['electron', './package.json', '../package.json'],
    write: false, outfile: 'release.js', logLevel: 'silent',
  })
  for (const [file, info] of Object.entries(result.metafile.inputs)) {
    if (!/^(?:[a-z][a-z0-9-]*\.cjs|renderer\/[a-z][a-z0-9-]*\.js)$/.test(file) ||
        ['start.cjs', 'build-mac.cjs'].includes(file)) throw Error('Unreviewed source ' + file)
    for (const dep of info.imports) {
      if (dep.external && !/^(?:node:|electron$|\.{1,2}\/package\.json$)/.test(dep.path))
        throw Error('Unreviewed dependency ' + dep.path)
    }
  }
  for (const warning of result.warnings) {
    if (warning.id !== 'duplicate-object-key') throw Error(warning.text)
  }
  return checked(entry, result.outputFiles[0].text, result.outputFiles.length !== 1)
}

module.exports = { checked, bundle }
