'use strict'

const assert = require('node:assert/strict')

async function checkLayout(page) {
  const wrapped = await page.evaluate(() => {
    const view = document.querySelector('#scoreView'), saved = view.getAttribute('style')
    const header = document.querySelector('header'), oldWidth = header.style.width
    const results = []
    try {
      for (const w of [920, 1024, 1100, 1223, 1290, 1411]) {
        header.style.width = w + 'px'
        if (header.querySelector('[data-cmd=export]').getBoundingClientRect().right > header.getBoundingClientRect().right)
          results.push([w, 'export'])
      }
      const toolbar = view.querySelector('.toolbar')
      for (const w of [390, 391, 405, 406, 435, 436, 485, 486, 530, 531, 555, 556, 630, 631, 680, 681, 740, 741, 800, 801, 850, 851, 920, 921]) {
        view.style.width = view.style.minWidth = view.style.maxWidth = w + 'px'
        if (toolbar.scrollWidth > toolbar.clientWidth) results.push([w, 'playback', toolbar.scrollWidth])
      }
      for (const w of [841, 860, 891, 920, 966, 983, 1024, 1051, 1081, 1091, 1100, 1151, 1190, 1280, 1291, 1311, 1350, 1411, 1440]) {
        view.style.width = w + 'px'
        view.style.minWidth = w + 'px'
        view.style.maxWidth = w + 'px'
        const rows = [...view.querySelectorAll('#editStrip > .editRow')].filter(row => !row.hidden)
        for (const row of rows) {
          const elements = [...row.children].map(c => c.getBoundingClientRect()).filter(r => r.height)
          if (Math.max(...elements.map(r => r.top)) >= Math.min(...elements.map(r => r.bottom)) ||
              row.scrollWidth > row.clientWidth) results.push([w, row.id || 'durations'])
        }
      }
    } finally {
      header.style.width = oldWidth
      if (saved == null) view.removeAttribute('style')
      else view.setAttribute('style', saved)
    }
    return results
  })
  assert.deepEqual(wrapped, [])
}

module.exports = { checkLayout }
