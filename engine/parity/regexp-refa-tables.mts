// Writes the case folding and Unicode property tables refa 0.12.1 (MIT) carries, which regexp-ast-analysis and so
// eslint-plugin-regexp compare character sets with, for the engine's regexp rules
// (`src/typescript/rules/regexp/analysis/chars/data/`). refa's tables are of an older Unicode version than Node's.
// Usage: node engine/parity/regexp-refa-tables.mts <out folder>
// refa keeps the tables in its bundle's top-level scope; this script evaluates a copy of the bundle that exports them.
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire, Module } from 'node:module';
import path from 'node:path';

const [out] = process.argv.slice(2);
if (out === undefined) {
  throw new Error('usage: regexp-refa-tables.mts <out folder>');
}

type Range = { readonly min: number; readonly max: number };
type Tables = {
  readonly _a: Record<string, string>;
  readonly va: Record<string, string>;
  readonly ya: Record<string, string>;
  readonly yx: Record<string, readonly Range[]>;
  readonly fe: Record<string, readonly Range[]>;
  readonly es: Record<string, readonly Range[]>;
  readonly Zl: Record<string, readonly Range[]>;
  readonly Yl: Record<string, readonly number[]>;
  readonly nc: Record<string, readonly number[]>;
};

const require = createRequire(import.meta.url);
const bundle = require.resolve('refa');
const copy = new Module(bundle) as Module & { _compile(code: string, file: string): void };
copy.paths = require.resolve.paths('refa') ?? [];
const exported = ';exports.__tables = { _a, va, ya, yx, fe, es, Zl, Yl, nc };';
copy._compile(readFileSync(bundle, 'utf8') + exported, bundle);
const tables = (copy.exports as { __tables: Tables }).__tables;

const hex = (code: number) => code.toString(16);
const ranges = (set: readonly Range[]) =>
  set.map(({ min, max }) => (min === max ? hex(min) : `${hex(min)}-${hex(max)}`)).join(',');

const lines: string[] = [];
const aliases: [string, Record<string, string>][] = [
  ['binary', tables._a],
  ['gc', tables.va],
  ['script', tables.ya],
];
for (const [kind, table] of aliases) {
  for (const [alias, key] of Object.entries(table)) {
    lines.push(`=\t${kind}\t${alias}\t${key}`);
  }
}
const sets: [string, Record<string, readonly Range[]>][] = [
  ['binary', tables.yx],
  ['gc', tables.fe],
  ['sc', tables.es],
  ['scx', tables.Zl],
];
for (const [kind, table] of sets) {
  for (const [key, set] of Object.entries(table)) {
    lines.push(`${kind}\t${key}\t${ranges(set)}`);
  }
}
writeFileSync(path.join(out, 'properties.tsv'), `${lines.join('\n')}\n`);

function orbits(table: Record<string, readonly number[]>): string {
  const unique = new Set(Object.values(table).map((orbit) => orbit.map(hex).join(',')));
  return `${[...unique].join('\n')}\n`;
}
writeFileSync(path.join(out, 'folding-unicode.txt'), orbits(tables.Yl));
writeFileSync(path.join(out, 'folding-utf16.txt'), orbits(tables.nc));
