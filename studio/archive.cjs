'use strict';

const { crc32, deflateRaw } = require('node:zlib');
const compress = require('node:util').promisify(deflateRaw);

// Classic ZIP with UTF-8 filenames and no external programs. Entries come from
// the project's allowlist. Process one file at a time and stay far below ZIP64.
async function writeZip(output, entries) {
  if (entries.length > 1024) throw new Error('Choose fewer files. The archive limit is 1,024 entries.');
  const names = new Set();
  const central = [];
  let offset = 0;
  let total = 0;
  const now = new Date();
  const dosTime = now.getHours() << 11 | now.getMinutes() << 5 | now.getSeconds() >> 1;
  const dosDate = (now.getFullYear() - 1980) << 9 | (now.getMonth() + 1) << 5 | now.getDate();

  for (const entry of entries) {
    const normalized = entry.name.normalize('NFC');
    const directory = normalized.endsWith('/');
    const key = (directory ? normalized.slice(0, -1) : normalized).toLowerCase();
    if (/[\\:\x00-\x1f]/.test(key) || key.split('/').some(s => !s || s === '.' || s === '..')) {
      throw new Error('Invalid project archive path.');
    }
    if (names.has(key)) throw new Error('Duplicate portable ZIP entry ' + normalized);
    names.add(key);
    const name = Buffer.from(normalized);
    const data = directory ? Buffer.alloc(0) : await entry.read();
    total += data.length;
    if (total > 512 * 1024 ** 2) throw new Error('The selected files exceed the 512 MiB archive limit.');
    const payload = !data.length || /\.(mp3|mscz|mxl)$/i.test(normalized) ? data : await compress(data, { level: 4 });
    const useDeflate = payload.length < data.length;
    const body = useDeflate ? payload : data;

    const local = Buffer.alloc(30);
    local.writeUInt32LE(0x04034b50);
    local.writeUInt16LE(20, 4);
    local.writeUInt16LE(0x800, 6);
    local.writeUInt16LE(useDeflate ? 8 : 0, 8);
    local.writeUInt16LE(dosTime, 10);
    local.writeUInt16LE(dosDate, 12);
    local.writeUInt32LE(crc32(data), 14);
    local.writeUInt32LE(body.length, 18);
    local.writeUInt32LE(data.length, 22);
    local.writeUInt16LE(name.length, 26);

    const record = Buffer.alloc(46);
    record.writeUInt32LE(0x02014b50);
    record.writeUInt16LE(20, 4);
    local.copy(record, 6, 4);
    if (directory) record.writeUInt32LE(0x10, 38); // DOS directory attribute
    record.writeUInt32LE(offset, 42);
    central.push(record, name);
    await output.writeFile(local);
    await output.writeFile(name);
    await output.writeFile(body);
    offset += local.length + name.length + body.length;
  }

  const table = Buffer.concat(central);
  const footer = Buffer.alloc(22);
  footer.writeUInt32LE(0x06054b50);
  footer.writeUInt16LE(entries.length, 8);
  footer.writeUInt16LE(entries.length, 10);
  footer.writeUInt32LE(table.length, 12);
  footer.writeUInt32LE(offset, 16);
  await output.writeFile(table);
  await output.writeFile(footer);
}

module.exports = { writeZip };
