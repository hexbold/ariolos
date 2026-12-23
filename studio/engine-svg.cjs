'use strict'

const { EngineError } = require('./engine-process.cjs')

// Accepts only the outline SVG of ariolos-engrave app_page_svg: no text nodes, CSS,
// external references, events or HTML. Consumers still use <img>, not innerHTML.
const attributes = new Set([
  'class', 'data-system', 'data-role', 'data-a', 'data-derived', 'data-cursor-k',
  'data-cursor-columns', 'aria-label', 'viewBox', 'd', 'points', 'transform', 'x', 'y',
  'stroke-width', 'stroke-linecap',
])

function rejected() {
  throw new EngineError('engine_protocol', 'The engraver returned an unsupported SVG page.')
}

function validateSVG(svg) {
  if (typeof svg !== 'string' || !svg.startsWith('<svg ') || !svg.trimEnd().endsWith('</svg>')) rejected()
  const tag = /<(\/?)(svg|defs|path|g|use|polygon)\b/y
  const attr = / ([a-zA-Z-]+)="([^"<]*)"/y
  const missing = /<!-- missing glyph U\+[0-9A-F]+ -->/y
  const stack = []
  let i = 0
  while (i < svg.length) {
    if (svg[i] === '\n') { i++; continue }
    missing.lastIndex = i
    if (missing.test(svg)) { i = missing.lastIndex; continue }
    tag.lastIndex = i
    const node = tag.exec(svg)
    if (!node) rejected()
    const [, closing, name] = node
    i = tag.lastIndex
    if (closing) {
      if (stack.pop() !== name || svg[i++] !== '>') rejected()
      continue
    }
    if ((name === 'svg') !== !stack.length || (name === 'svg' && node.index !== 0)) rejected()
    while (svg[i] === ' ') {
      attr.lastIndex = i
      const pair = attr.exec(svg)
      if (!pair) rejected()
      const [, key, value] = pair
      if (key === 'id') {
        if (name !== 'path' || !/^[a-zA-Z][a-zA-Z0-9]*$/.test(value)) rejected()
      } else if (key === 'href') {
        if (name !== 'use' || !/^#[a-zA-Z][a-zA-Z0-9]*$/.test(value)) rejected()
      } else if (key === 'xmlns') {
        if (name !== 'svg' || value !== 'http://www.w3.org/2000/svg') rejected()
      } else if (key === 'fill' || key === 'stroke') {
        if (value !== 'currentColor' && value !== 'none') rejected()
      } else if (!attributes.has(key)) rejected()
      i = attr.lastIndex
    }
    if (svg[i] === '/') i++
    else stack.push(name)
    if (svg[i++] !== '>' || stack.length > 12) rejected()
  }
  if (stack.length) rejected()
}

// Most pages of a new revision are the ones just accepted. Compare their text
// instead of reading it again. Two lists cover a score and one of its parts.
let accepted = []

function validatePages(pages) {
  if (!Array.isArray(pages) || !pages.length) rejected()
  for (const [i, page] of pages.entries()) {
    if (![page?.width_mm, page?.height_mm].every(n => Number.isFinite(n) && n > 0) ||
        !Array.isArray(page.anchors) || !Array.isArray(page.measures)) rejected()
    if (typeof page.svg !== 'string' || !accepted.some(list => list[i] === page.svg)) validateSVG(page.svg)
  }
  accepted = [pages.map(page => page.svg), ...accepted.slice(0, 1)]
}

// Each page keeps its own coordinate system and physical size. Glyph definitions
// and <use> fragment references share the outer document's ID space.
function svgDocument(pages) {
  const width = Math.max(...pages.map(page => page.width_mm))
  const height = pages.reduce((sum, page) => sum + page.height_mm, 0)
  const sections = ['<svg xmlns="http://www.w3.org/2000/svg" width="' + width + 'mm" height="' + height +
    'mm" viewBox="0 0 ' + width + ' ' + height + '">\n']
  let y = 0
  for (const [index, page] of pages.entries()) {
    const x = (width - page.width_mm) / 2
    const placement = '<svg x="' + x + '" y="' + y + '" width="' + page.width_mm + '" height="' + page.height_mm + '" '
    sections.push(page.svg.replace('<svg ', placement).replace(/ (id="|href="#)/g, ' $1p' + index + '_'))
    y += page.height_mm
  }
  sections.push('</svg>\n')
  return Buffer.from(sections.join(''))
}

module.exports = { validatePages, svgDocument }
