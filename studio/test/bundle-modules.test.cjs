'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')

test('macOS bundle lists only the runtime modules, including lazily loaded edit commands', () => {
  const read = file => fs.readFileSync(path.join(__dirname, '..', file), 'utf8')
  const manifest = read('build-mac.cjs')
  const files = new Set(['main.cjs', 'preload.cjs', 'cli.cjs'])
  for (const file of files) {
    for (const [,name] of read(file).matchAll(/require\(['"]\.\/([a-z0-9-]+\.cjs)['"]\)/g)) files.add(name)
  }
  const bundled = new Set(Array.from(manifest.matchAll(/['"]([a-z0-9-]+\.cjs)['"]/g), match => match[1]))
  assert.deepEqual(bundled, files)
  assert.ok(files.has('edit.cjs') && files.has('hairpin-transition.cjs'))
})
