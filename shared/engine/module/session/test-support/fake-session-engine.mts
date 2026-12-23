import { chmodSync, writeFileSync } from 'node:fs';
import path from 'node:path';

export const EXECUTABLE_MODE = 0o755;
const SESSION_ENGINE = [
  "const fs = require('node:fs');",
  "const path = require('node:path');",
  'const [log, ...args] = process.argv.slice(2);',
  "fs.appendFileSync(log, args.join(' ') + '\\n');",
  "if (args.includes('java-module')) {",
  "  const request = JSON.parse(fs.readFileSync(args.at(-1), 'utf8'));",
  '  fs.writeFileSync(request.handBack, JSON.stringify({ families: [] }));',
  '}',
  "if (args.includes('session')) {",
  "  const inbox = args[args.indexOf('--inbox') + 1];",
  "  fs.writeFileSync(path.join(inbox, 'alive'), String(Date.now()));",
  "  fs.writeFileSync(path.join(inbox, 'session.json'), JSON.stringify({ pid: process.pid }));",
  '  const wait = setInterval(() => {',
  "    fs.writeFileSync(path.join(inbox, 'alive'), String(Date.now()));",
  "    if (fs.existsSync(path.join(inbox, 'finish'))) {",
  "      fs.rmSync(path.join(inbox, 'session.json'));",
  '      clearInterval(wait);',
  '    }',
  '  }, 20);',
  '}',
].join('\n');

export function fakeSessionEngine(root: string): { binary: string; log: string } {
  const script = path.join(root, 'engine.cjs');
  const log = path.join(root, 'engine.log');
  writeFileSync(script, SESSION_ENGINE);
  const binary = path.join(root, `engine`);
  writeFileSync(binary, `#!/bin/sh\nexec "${process.execPath}" "${script}" "${log}" "$@"\n`);
  chmodSync(binary, EXECUTABLE_MODE);
  return { binary, log };
}
