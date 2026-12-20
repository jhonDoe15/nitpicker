// Writes every `\p{...}` spelling Node's RegExp accepts with its canonical key, then the code points each key
// matches, for the engine's Unicode property overlay (`src/typescript/unicode/`).
// Usage: node engine/parity/unicode-properties-expected.mts <PropertyAliases.txt> <PropertyValueAliases.txt> <out.tsv>
// The two alias files come from the Unicode Character Database of the Unicode version Node reports.
import { readFileSync, writeFileSync } from 'node:fs';

const [propertyAliases, valueAliases, out] = process.argv.slice(2);
if (propertyAliases === undefined || valueAliases === undefined || out === undefined) {
  throw new Error('usage: unicode-properties-expected.mts <PropertyAliases.txt> <PropertyValueAliases.txt> <out.tsv>');
}

function rows(path: string): string[][] {
  return readFileSync(path, 'utf8')
    .split('\n')
    .map((line) => line.replace(/#.*/u, '').trim())
    .filter((line) => line !== '')
    .map((line) => line.split(';').map((field) => field.trim()));
}

function accepted(spelling: string): boolean {
  try {
    new RegExp(`\\p{${spelling}}`, 'u');
    return true;
  } catch {
    return false;
  }
}

const keys = new Map<string, string>();
function offer(spelling: string, key: string): void {
  if (!keys.has(spelling) && accepted(spelling)) {
    keys.set(spelling, key);
  }
}

for (const name of ['Any', 'ASCII', 'Assigned']) {
  offer(name, name);
}
for (const [short, long, ...more] of rows(propertyAliases)) {
  if (short === undefined || long === undefined) {
    continue;
  }
  for (const name of [short, long, ...more]) {
    offer(name, long);
  }
}
const named: Record<string, [string[], (short: string, long: string) => string]> = {
  gc: [['General_Category', 'gc'], (short) => `gc=${short}`],
  sc: [['Script', 'sc'], (_, long) => `sc=${long}`],
  scx: [['Script_Extensions', 'scx'], (_, long) => `scx=${long}`],
};
for (const [property, short, long, ...more] of rows(valueAliases)) {
  if (property === undefined || short === undefined || long === undefined) {
    continue;
  }
  const scripts = property === 'sc' ? ['sc', 'scx'] : [property];
  for (const kind of scripts) {
    const entry = named[kind];
    if (entry === undefined) {
      continue;
    }
    const [names, key] = entry;
    for (const value of [short, long, ...more]) {
      if (kind === 'gc') {
        offer(value, key(short, long));
      }
      for (const name of names) {
        offer(`${name}=${value}`, key(short, long));
      }
    }
  }
}

function runs(key: string): string {
  const pattern = new RegExp(`^\\p{${key}}$`, 'u');
  const found: string[] = [];
  let start = -1;
  for (let code = 0; code <= 0x110000; code += 1) {
    if (code >= 0xd800 && code <= 0xdfff) {
      continue;
    }
    const hit = code <= 0x10ffff && pattern.test(String.fromCodePoint(code));
    if (hit && start < 0) {
      start = code;
    } else if (!hit && start >= 0) {
      found.push(`${start.toString(16)}-${(code - 1).toString(16)}`);
      start = -1;
    }
  }
  return found.join(',');
}

const lines = [...keys].map(([spelling, key]) => `=\t${spelling}\t${key}`);
for (const key of new Set(keys.values())) {
  lines.push(`${key}\t${runs(key)}`);
}
writeFileSync(out, `${lines.join('\n')}\n`);
