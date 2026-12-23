'use strict';

const { paths, launch } = require('./launch.cjs');

function start(args) {
  if (args.length > 1 || args[0] === '--help') {
    console.log('Usage: node start.cjs [project-folder | Project.ariolos]');
    process.exitCode = args.length > 1 ? 2 : 0;
    return;
  }
  const child = launch(args[0]);
  child.on('error', error => { console.error(error.message); process.exitCode = 1; });
  child.on('exit', code => { process.exitCode = code ?? 1; });
  for (const signal of ['SIGINT', 'SIGTERM']) {
    process.once(signal, () => { if (!child.killed) child.kill(signal); });
  }
}

if (require.main === module) {
  try { start(process.argv.slice(2)); }
  catch (error) { console.error(error.message); process.exitCode = 1; }
}
module.exports = { paths };
