'use strict'

// Fetch the MuseScore General HQ sound bank (MIT licence) for playback and audio export.
// Usage: node scripts/fetch-sounds.cjs [output.sf3]
const fs = require('node:fs')
const https = require('node:https')
const path = require('node:path')
const { createHash } = require('node:crypto')
const { inflateRawSync } = require('node:zlib')

const source = 'https://s3.amazonaws.com/extensions.musescore.org/3.5/extensions/MUSFE.muxt'
const archiveHash = 'c84b3135fc643138533fbdb31757bb91887002b2fc7d234c1b8b0e15bdb21815'
const entry = 'soundfonts/MuseScore_General_HQ.sf3'
const bankHash = '59808788ee5d6e1b908f2b5ec717aba529c96973903c68139a35835f6db8d511'
const limit = 128 * 1024 ** 2
const hash = data => createHash('sha256').update(data).digest('hex')

// Download into memory. Redirects are followed on the same host only.
function download(url, redirects = 3) {
  return new Promise((resolve, reject) => {
    const request = https.get(url, response => {
      const { statusCode, headers } = response
      if (statusCode >= 300 && statusCode < 400 && headers.location) {
        response.resume()
        const next = new URL(headers.location, url)
        if (next.protocol !== 'https:' || next.host !== new URL(url).host || !redirects)
          return reject(Error('Refused the redirect to ' + next.href))
        return resolve(download(next.href, redirects - 1))
      }
      if (statusCode !== 200) {
        response.resume()
        return reject(Error('The download failed with HTTP ' + statusCode + '.'))
      }
      const chunks = []
      let size = 0
      response.on('data', chunk => {
        size += chunk.length
        if (size > limit) return request.destroy(Error('The download is larger than expected.'))
        chunks.push(chunk)
      })
      response.on('end', () => response.complete ? resolve(Buffer.concat(chunks))
        : reject(Error('The download ended early.')))
      response.on('error', reject)
    })
    request.on('error', reject)
    request.setTimeout(60000, () => request.destroy(Error('The download timed out.')))
  })
}

// Read one file from a classic ZIP through its central directory.
function extract(zip, name) {
  let end = zip.length - 22
  while (end >= 0 && zip.readUInt32LE(end) !== 0x06054b50) end--
  if (end < 0) throw Error('The download is not a ZIP archive.')
  let at = zip.readUInt32LE(end + 16)
  for (let left = zip.readUInt16LE(end + 10); left; left--) {
    if (zip.readUInt32LE(at) !== 0x02014b50) break
    const method = zip.readUInt16LE(at + 10)
    const packed = zip.readUInt32LE(at + 20)
    const size = zip.readUInt32LE(at + 24)
    const nameLength = zip.readUInt16LE(at + 28)
    const local = zip.readUInt32LE(at + 42)
    if (zip.toString('utf8', at + 46, at + 46 + nameLength) === name) {
      if (zip.readUInt32LE(local) !== 0x04034b50) break
      const start = local + 30 + zip.readUInt16LE(local + 26) + zip.readUInt16LE(local + 28)
      const body = zip.subarray(start, start + packed)
      const data = method === 0 ? body : method === 8 ? inflateRawSync(body, { maxOutputLength: limit }) : null
      if (!data || data.length !== size) break
      return data
    }
    at += 46 + nameLength + zip.readUInt16LE(at + 30) + zip.readUInt16LE(at + 32)
  }
  throw Error('Cannot read ' + name + ' from the archive.')
}

async function fetchSounds(output) {
  if (fs.lstatSync(output, { throwIfNoEntry: false })) {
    if (!fs.statSync(output).isFile() || hash(fs.readFileSync(output)) !== bankHash)
      throw Error(output + ' is not the expected sound bank. Remove it and run this again.')
    return console.log('The sound bank is already at ' + output)
  }
  const archive = await download(source)
  if (hash(archive) !== archiveHash) throw Error('The downloaded archive does not have the expected SHA-256.')
  const bank = extract(archive, entry)
  if (hash(bank) !== bankHash) throw Error('The sound bank in the archive does not have the expected SHA-256.')
  fs.mkdirSync(path.dirname(output), { recursive: true })
  const pending = output + '.' + process.pid + '.partial'
  try {
    fs.writeFileSync(pending, bank, { flag: 'wx' })
    fs.renameSync(pending, output)
  } finally {
    fs.rmSync(pending, { force: true })
  }
  console.log('Fetched the sound bank to ' + output)
}

if (require.main === module) {
  fetchSounds(path.resolve(process.argv[2] || path.join(__dirname, '../assets/MuseScore_General_HQ.sf3')))
    .catch(error => { console.error(error.message); process.exitCode = 1 })
}
