import { createReadStream, readFileSync } from 'node:fs';
import path from 'node:path';
import { createInterface } from 'node:readline';
import { pathToFileURL } from 'node:url';

type Call = { readonly file: string; readonly line: number };
type Fact = {
  readonly file: string;
  readonly line: number;
  readonly name: string;
  readonly incomplete: string | null;
  readonly calls: readonly Call[];
};
type Position = { readonly line: number; readonly character: number };
type Entry = {
  id: number;
  type: string;
  label: string;
  uri?: string;
  start?: Position;
  end?: Position;
  outV?: number;
  inV?: number;
  inVs?: number[];
  document?: number;
  shard?: number;
  property?: string;
};
type Range = { file: string; line: number; start: number; end: number };

const [project = '.', factsFile = '', lsifFile = ''] = process.argv.slice(2);
const root = `${pathToFileURL(path.resolve(project)).href}/`;
const facts = (JSON.parse(readFileSync(factsFile, 'utf8')) as { functions: Fact[] }).functions;

const documents = new Map<number, string>();
const ranges = new Map<number, Range>();
const next = new Map<number, number>();
const referenceResult = new Map<number, number>();
const items = new Map<number, number[]>();
const definitions = new Map<number, number[]>();

for await (const line of createInterface({
  input: createReadStream(lsifFile),
  crlfDelay: Infinity,
})) {
  if (line === '') {
    continue;
  }
  const entry = JSON.parse(line) as Entry;
  if (entry.label === 'document') {
    documents.set(entry.id, (entry.uri ?? '').replace(root, ''));
  } else if (entry.label === 'range' && entry.start !== undefined) {
    const at = entry.start;
    ranges.set(entry.id, {
      file: '',
      line: at.line + 1,
      start: at.character,
      end: entry.end?.character ?? 0,
    });
  } else if (entry.label === 'contains') {
    const file = documents.get(entry.outV ?? 0);
    for (const id of file === undefined ? [] : (entry.inVs ?? [])) {
      const range = ranges.get(id);
      if (range !== undefined) {
        range.file = file ?? '';
      }
    }
  } else if (entry.label === 'next') {
    next.set(entry.outV ?? 0, entry.inV ?? 0);
  } else if (entry.label === 'textDocument/references') {
    referenceResult.set(entry.outV ?? 0, entry.inV ?? 0);
  } else if (entry.label === 'item') {
    const into = entry.property === 'definitions' ? definitions : items;
    const list = into.get(entry.outV ?? 0) ?? [];
    list.push(...(entry.inVs ?? []));
    into.set(entry.outV ?? 0, list);
  }
}

const sources = new Map<string, string[]>();
function textOf(range: Range): string {
  const known =
    sources.get(range.file) ?? readFileSync(path.join(project, range.file), 'utf8').split('\n');
  sources.set(range.file, known);
  return known[range.line - 1] ?? '';
}

function imported(range: Range): boolean {
  const lines = sources.get(range.file) ?? [];
  for (let at = range.line - 1; at >= 0; at -= 1) {
    const line = lines[at] ?? '';
    if (at !== range.line - 1 && /[;}]\s*$/u.test(line)) {
      return false;
    }
    if (/^\s*(?:pub(?:\([^)]*\))?\s+)?use\s/u.test(line)) {
      return true;
    }
  }
  return false;
}

const byDeclaration = new Map<string, number>();
for (const [id, range] of ranges) {
  if (range.file !== '' && !range.file.startsWith('file:')) {
    const key = `${range.file}:${String(range.line)}:${textOf(range).slice(range.start, range.end)}`;
    const known = ranges.get(byDeclaration.get(key) ?? -1);
    if (known === undefined || range.start < known.start) {
      byDeclaration.set(key, id);
    }
  }
}

const complete = facts.filter((fact) => fact.incomplete === null);
const missed: string[] = [];
const unconfirmed: string[] = [];
const unknown: string[] = [];
let references = 0;
for (const fact of complete) {
  const name = fact.name;
  const declared = byDeclaration.get(`${fact.file}:${String(fact.line)}:${name}`);
  const set = declared === undefined ? undefined : next.get(declared);
  const result = set === undefined ? undefined : referenceResult.get(set);
  if (result === undefined) {
    unknown.push(`${name} (${fact.file}:${String(fact.line)})`);
    continue;
  }
  const declarations = new Set(definitions.get(result) ?? []);
  const seen = (items.get(result) ?? [])
    .filter((id) => !declarations.has(id) && id !== declared)
    .map((id) => ranges.get(id))
    .filter(
      (range): range is Range =>
        range !== undefined && range.file !== '' && !range.file.startsWith('file:'),
    )
    .filter((range) => {
      textOf(range);
      return !imported(range);
    });
  references += seen.length;
  const listed = new Set(fact.calls.map((call) => `${call.file}:${String(call.line)}`));
  const found = new Set(seen.map((range) => `${range.file}:${String(range.line)}`));
  missed.push(
    ...[...found]
      .filter((place) => !listed.has(place))
      .map((place) => `${name} (${fact.file}) from ${place}`),
  );
  unconfirmed.push(
    ...[...listed]
      .filter((place) => !found.has(place))
      .map((place) => `${name} (${fact.file}) from ${place}`),
  );
}

console.log(
  JSON.stringify({
    complete: complete.length,
    references,
    missed: missed.length,
    unconfirmed: unconfirmed.length,
    unknown: unknown.length,
    examples: {
      missed: missed.slice(0, 20),
      unconfirmed: unconfirmed.slice(0, 20),
      unknown: unknown.slice(0, 10),
    },
  }),
);
process.exitCode = missed.length + unconfirmed.length > 0 || references === 0 ? 1 : 0;
