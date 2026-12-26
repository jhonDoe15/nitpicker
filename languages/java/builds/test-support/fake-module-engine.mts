import { chmodSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fieldOf, listOf, parseJson, textOf } from '../../../../shared/values/readers.mts';

const EXECUTABLE_MODE = 0o755;
const FAKE_ENGINE = [
  "const fs = require('node:fs');",
  'const [log, ...args] = process.argv.slice(2);',
  "const at = args.indexOf('java-module');",
  "const request = at < 0 ? undefined : JSON.parse(fs.readFileSync(args[at + 1], 'utf8'));",
  'const families = request === undefined ? [{ command: args[0], arguments: args }] : request.families;',
  "fs.appendFileSync(log, JSON.stringify({ args, families: families.map((f) => f.command) }) + '\\n');",
  'for (const family of families) {',
  '  const list = family.arguments;',
  '  const value = (flag) => list[list.indexOf(flag) + 1];',
  "  if (family.command === 'java-structure') {",
  "    fs.writeFileSync(value('--structure'), '[]\\n');",
  "    fs.writeFileSync(value('--classes'), '{}\\n');",
  "  } else if (family.command === 'spring-arch') {",
  "    fs.writeFileSync(request === undefined ? list[1] : list[0], '[]\\n');",
  "  } else if (family.command === 'cpd') {",
  "    fs.writeFileSync(value('--report'), '<pmd-cpd/>\\n');",
  '  } else {',
  "    const listed = list.includes('--files') ? fs.readFileSync(value('--files'), 'utf8') : '';",
  "    const files = listed.split('\\n').filter(Boolean);",
  "    fs.writeFileSync(value('--out'), JSON.stringify({ schemaVersion: 1, files: files.length, findings: [], handBacks: [] }));",
  '  }',
  '}',
  'if (request !== undefined) fs.writeFileSync(request.handBack, JSON.stringify({ families: [] }));',
].join('\n');

export function fakeEngine(root: string): { readonly binary: string; readonly log: string } {
  const script = path.join(root, 'engine.cjs');
  const log = path.join(root, 'engine-calls.jsonl');
  writeFileSync(script, FAKE_ENGINE);
  const binary = path.join(root, 'nitpicker-engine');
  writeFileSync(binary, `#!/bin/sh\nexec "${process.execPath}" "${script}" "${log}" "$@"\n`);
  chmodSync(binary, EXECUTABLE_MODE);
  return { binary, log };
}

export function engineFamilyCalls(log: string): string[][] {
  return readFileSync(log, 'utf8')
    .trim()
    .split(/\r\n|\r|\n/u)
    .map((line) => listOf(fieldOf(parseJson(line), 'families')).map(textOf));
}
