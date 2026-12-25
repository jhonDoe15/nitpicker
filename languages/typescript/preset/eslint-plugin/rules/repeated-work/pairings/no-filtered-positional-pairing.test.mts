import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from './no-filtered-positional-pairing.mts';

const tester = typescriptRuleTester();
const cases = (block: string) => block.trim().split('\n\n');

const PAIRED = (filtered: string) => ({ messageId: 'filteredPairing', data: { filtered } });

tester.run('no-filtered-positional-pairing', rule, {
  valid: cases(`
export function f(xs: string[]) { const unique = xs.filter((x) => x.length > 0); const sizes = sizesOf(unique);
  return unique.map((spec, index) => ({ spec, size: sizes[index] })); }
declare function sizesOf(xs: string[]): number[];

export function f(a: number[]) { const kept = a.filter(Boolean); const labels = kept.map(String);
  return kept.map((x, i) => use(x, labels[i])); }
declare function use(...xs: unknown[]): void;

export function f(a: number[], out: number[]) { const kept = a.filter(Boolean); for (let i = 0; i < kept.length;
  i++) out[i] = kept[i]! * 2; }

export function f(rows: Row[]) { return rows.filter((r) => r.ok).map((row, i) => use(row.cells[i])); }
declare function use(...xs: unknown[]): void;

export function f(rows: Row[]) { return rows.filter((r) => r.ok).map((row, i) => { const cells = row.slice();
  return use(cells[i]); }); }
declare function use(...xs: unknown[]): void;

const COLORS = ["red", "blue"];
export function f(series: Row[]) { return series.filter((s) => s.visible).map((s, i) => use(s, COLORS[i])); }
declare function use(...xs: unknown[]): void;

export function f(a: number[], b: number[]) { const ka = a.filter((x) => x>0); const kb = b.filter((x) => x > 0);
  return ka.map((x, i) => x + kb[i]!); }

export function f(a: number[], b: number[]) { return a.map((x, i) => x + b[i]!); }

export function f(a: number[], b: number[]) { const kept = a.filter((x) => x > 0); return kept.map((x) => x * 2); }

export function f(a: number[], b: number[]) { const ka = a.filter((x) => x > 0); const kb = b.filter((x) => x > 0);
  return ka.map((x, i) => x + kb[i]!); }

export function f(a: number[]) { const kept = a.filter((x) => x > 0); return kept.map((x, i) => x + kept[i]!); }

export function f(a: number[], b: number[]) { const pairs = a.map((x, i) => [x, b[i]!] as const);
  return pairs.filter(([x]) => x > 0); }

export function f(a: number[], b: number[]) { for (let i = 0; i < a.length; i++) { use(a[i], b[i]); } }
declare function use(...xs: unknown[]): void;

export function f(a: number[]) { const kept = a.filter((x) => x > 0); for (let i = 0; i < kept.length; i++) {
  use(kept[i]); } }
declare function use(...xs: unknown[]): void;

export function f(a: number[], b: number[]) { return zip(a, b); }
declare function zip<A, B>(a: A[], b: B[]): [A, B][];

export function f(a: number[], b: number[]) { const ka = a.sort(); const kb = b.sort();
  return ka.map((x, i) => x + kb[i]!); }

export function f(a: number[], b: number[], mode: "reverse") { const ka = a[mode](); const kb = b.sort();
  return ka.map((x, i) => x + kb[i]!); }

export function f(a: number[], b: number[], run: "map") { return a[run]((x, i) => x + b[i]!); }

export function f(a: number[], b: number[], n: number) { for (let i = 0; i < n; i++) { use(a[i], b[i]); } }
declare function use(...xs: unknown[]): void;

export function f(n: number) { for (;;) { if (n > 0) break; } }

export function f(a: number[], b: number[]) { for (let i = 0; i <= a.length; i++) { use(a[i], b[i]); } }
declare function use(...xs: unknown[]): void;

export function f(a: number[], b: number[]) { let i = 0; for (i = 0; i < a.length; i++) { use(a[i], b[i]); } }
declare function use(...xs: unknown[]): void;

export class Box { a: number[] = []; b: number[] = []; run() { for (let i = 0; i < this.a.length; i++) {
  use(this.a[i], this.b[i]); } } }
declare function use(...xs: unknown[]): void;

declare const NAMES: string[];
export function f(holes: number[], taken: Set<string>) { const free = NAMES.filter((name) => !taken.has(name));
  if (holes.length > free.length) { return []; }
  return holes.map((hole, i) => [hole, free[i]]); }

declare const NAMES: string[];
export function f(holes: number[], taken: Set<string>) { const free = NAMES.filter((name) => !taken.has(name));
  if (free.length < holes.length) throw new Error();
  return holes.map((hole, i) => [hole, free[i]]); }

export function f(args: number[], wanted: number[]) { const kept = args.filter((x) => x > 0);
  if (kept.length !== wanted.length) { return; } return kept.map((x, i) => x + wanted[i]!); }

export function f(args: number[], wanted: number[], strict: boolean) { const kept = args.filter((x) => x > 0);
  if (strict || wanted.length != kept.length) throw new Error(); for (let i = 0; i < kept.length; i++) {
  use(kept[i], wanted[i]); } }
declare function use(...xs: unknown[]): void;

export function f(entries: number[]) { const blobs = entries.filter((x) => x > 0);
  const input = blobs.map(String).join(); const sizes = read(input).split(",");
  return blobs.map((x, i) => [x, sizes[i]]); }
declare function read(input: string): string;

export async function f(entries: number[]) { const blobs = entries.filter((x) => x > 0);
  const sizes = await read(blobs.map(String)); return blobs.map((x, i) => [x, sizes[i]]); }
declare function read(input: string[]): Promise<string[]>;

export function f(nodes: number[], atoms: number[]) { const kept = nodes.filter((x) => x > 0);
  return kept.length === atoms.length && kept.every((node, i) => node === atoms[i]); }

export function f(nodes: number[], atoms: number[]) { const kept = nodes.filter((x) => x > 0);
  return kept.length === atoms.length && kept.every((node, i) => same(node, atoms[i])); }
declare function same(a: number, b?: number): boolean;

export function f(nodes: number[], atoms: number[]) { const kept = nodes.filter((x) => x > 0);
  return kept.length === atoms.length && kept.every(function (node, i) { return node === atoms[i]; }); }

export function f(nodes: number[], atoms: number[]) { const kept = nodes.filter((x) => x > 0);
  if (kept.length === atoms.length) { return kept.map((node, i) => node + atoms[i]!); } return []; }

export function f(args: number[], wanted: number[], mode: number) { const kept = args.filter((x) => x > 0);
  switch (mode) { case 1: if (kept.length !== wanted.length) return; return kept.map((x, i) => x + wanted[i]!);
  default: return []; } }

export function f(args: number[], wanted: number[]) { const kept = args.filter((x) => x > 0);
  if (kept.length !== wanted.length) return; for (const value of wanted) { use(value, wanted[0], [...wanted]); }
  kept.forEach((x, i) => use(x, wanted[i])); return wanted; }
declare function use(...xs: unknown[]): void;

declare const args: number[]; declare const wanted: number[]; const kept = args.filter((x) => x > 0);
  if (kept.length !== wanted.length) throw new Error(); kept.forEach((x, i) => use(x, wanted[i]));
declare function use(...xs: unknown[]): void;
`),
  invalid: [
    {
      code: 'export function f(entries: number[], names: number[]) { const blobs = entries.filter((x) => x > 0); const count = blobs.map(String).length; const sizes = names.slice(count); return blobs.map((x, i) => [x, sizes[i]]); }',
      errors: [PAIRED('blobs')],
    },
    {
      code: 'export function f(entries: number[], names: number[]) { const blobs = entries.filter((x) => x > 0); const skip = blobs.map(String); const sizes = load(names, skip); return blobs.map((x, i) => [x, sizes[i]]); }',
      errors: [PAIRED('blobs')],
    },
    {
      code: 'export function f(entries: number[], names: number[]) { const blobs = entries.filter((x) => x > 0); const hashes = blobs.map(Number); const sizes = load(names, hashes.length); return blobs.map((x, i) => [x, sizes[i]]); }',
      errors: [PAIRED('blobs')],
    },
    {
      code: 'export function f(nodes: number[], atoms: number[]) { const kept = nodes.filter((x) => x > 0); return kept.every((node, i) => node === atoms[i]); }',
      errors: [PAIRED('kept')],
    },
    ...[
      'if (kept.length !== wanted.length) { warn(); }',
      'if (strict) { if (kept.length !== wanted.length) return; }',
      'if (kept.length !== wanted.length) return; kept.pop();',
      'if (kept.length !== wanted.length) return; kept.length = 1;',
      'if (kept.length === wanted.length) return;',
      'if (kept.length !== 3) return;',
      'if (kept.length !== wanted.length) return; delete kept[0];',
      'if (kept.length !== wanted.length) return; kept["pop"]();',
      'if (kept.length !== wanted.length && strict) return;',
      'if (kept.length !== wanted.length) return; kept.length--;',
      'if (kept.length !== wanted.length) return; wanted[wanted.length] = 1;',
      'if (kept.length !== wanted.length) return; kept!.pop();',
      'if (kept.length !== wanted.length) return; const alias = kept; alias.pop();',
      'if (kept.length !== wanted.length) return; warn(wanted);',
      'const trim = () => kept.pop(); if (kept.length !== wanted.length) return; trim();',
    ].map((check) => ({
      code: `export function f(args: number[], wanted: number[], strict: boolean) { const kept = args.filter((x) => x > 0); ${check} return kept.map((x, i) => x + wanted[i]!); }\ndeclare function warn(): void;`,
      errors: [PAIRED('kept')],
    })),
    {
      code: 'export function f(args: number[], wanted: number[], go: boolean) { const kept = args.filter((x) => x > 0); if (kept.length !== wanted.length) return; while (go) { kept.forEach((x, i) => use(x, wanted[i])); wanted.shift(); } }\ndeclare function use(...xs: unknown[]): void;',
      errors: [PAIRED('kept')],
    },
    {
      code: 'export function f(a: number[]) { const kept = a.filter((x) => x > 0); const small = a.filter((x) => x < 5); if (kept.length !== small.length) return; return kept.map((x, i) => x + small[i]!); }',
      errors: [PAIRED('kept')],
    },
    {
      code: 'export function f(args: number[], wanted: number[]) { const kept = args.filter((x) => x > 0); if (kept.length !== wanted.length) return; wanted = wanted.slice(1); return kept.map((x, i) => x + wanted[i]!); }',
      errors: [PAIRED('kept')],
    },
    {
      code: 'export function f(entries: number[]) { const blobs = entries.filter((x) => x > 0); const a = blobs.map(String); const b = read(a); const c = read(b); const d = read(c); const sizes = read(d); return blobs.map((x, i) => [x, sizes[i]]); }\ndeclare function read(input: string[]): string[];',
      errors: [PAIRED('blobs')],
    },
    {
      code: 'export async function f(entries: number[], sent: Promise<string[]>) { const blobs = entries.filter((x) => x > 0); const sizes = await sent; return blobs.map((x, i) => [x, sizes[i]]); }',
      errors: [PAIRED('blobs')],
    },
    {
      code: 'export function f(entries: number[], wide: boolean, a: string[], b: string[]) { const blobs = entries.filter((x) => x > 0); const sizes = wide ? a : b; return blobs.map((x, i) => [x, sizes[i]]); }',
      errors: [PAIRED('blobs')],
    },
    ...[
      'kept.every((node, i) => { return node === atoms[i]; })',
      'kept.every((node, i) => same(node, atoms[i]))',
      'Boolean(atoms) && kept.every((node, i) => node === atoms[i])',
      'kept.length >= atoms.length && kept.every((node, i) => node === atoms[i])',
    ].map((check) => ({
      code: `export function f(nodes: number[], atoms: number[]) { const kept = nodes.filter((x) => x > 0); return ${check}; }\ndeclare function same(a: number, b?: number): boolean;`,
      errors: [PAIRED('kept')],
    })),
    ...[
      { check: 'if (ready) { return []; }', items: 'holes' },
      { check: 'if (holes.length > free.length) { warn(); }', items: 'holes' },
      { check: '', items: 'load()' },
      { check: '', items: 'WIDE' },
      { check: '', items: 'missing' },
    ].map(({ check, items }) => ({
      code: `declare const NAMES: string[]; const WIDE = [1, 2]; export function f(holes: number[], taken: Set<string>, ready: boolean) { const free = NAMES.filter((name) => !taken.has(name)); ${check} return ${items}.map((hole, i) => [hole, free[i]]); }\ndeclare function warn(): void; declare function load(): number[];`,
      errors: [PAIRED('free')],
    })),
    {
      code: 'declare const NAMES: string[]; export function f(holes: number[], taken: Set<string>) { const free = NAMES.filter((name) => !taken.has(name)); return holes.map((hole, i) => [hole, free[i]]); }',
      errors: [PAIRED('free')],
    },
    {
      code: 'declare const NAMES: string[]; export function f(holes: number[], taken: Set<string>) { const free = NAMES.filter((name) => !taken.has(name)); if (free.length > holes.length) { return []; } return holes.map((hole, i) => [hole, free[i]]); }',
      errors: [PAIRED('free')],
    },
    {
      code: 'export function f(a: number[], b: number[]) { const ka = a.filter((x) => x > 0).map((x) => x * 2); return ka.map((x, i) => x + b[i]!); }',
      errors: [PAIRED('ka')],
    },
    {
      code: 'export function f(b: number[]) { const ka = load(); const kb = b.filter((y) => y > 0); return ka.map((x, i) => x + kb[i]!); }\ndeclare function load(): number[];',
      errors: [PAIRED('kb')],
    },
    {
      code: 'export function f(params: Type[], wanted: Type[]) { const declared = params.map(substitute).filter((kind) => !kind.isVariable); return declared.map((d, i) => unify(wanted[i]!, d)); }\ndeclare function substitute(t: Type): Type;\ndeclare function unify(a: Type, b: Type): void;',
      errors: [PAIRED('declared')],
    },
    {
      code: 'export function f(a: number[], b: number[]) { const kept = b.filter((y) => y > 0); a.forEach((x, i) => use(x, kept[i])); }\ndeclare function use(...xs: unknown[]): void;',
      errors: [PAIRED('kept')],
    },
    {
      code: 'export function f(a: number[], b: number[]) { const kept = a.filter((x) => x > 0); for (let i = 0; i < kept.length; i++) { use(kept[i], b[i]); } }\ndeclare function use(...xs: unknown[]): void;',
      errors: [PAIRED('kept')],
    },
    {
      code: 'import { zip } from "lodash";\nexport function f(a: number[], b: number[]) { return zip(a.filter((x) => x > 0), b); }',
      errors: [PAIRED('a.filter((x) => x > 0)')],
    },
    {
      code: 'export function f(a: number[], b: number[]) { const ka = a.filter((x) => x > 0); const kb = b.filter((x) => x < 0); return ka.map((x, i) => x + kb[i]!); }',
      errors: [PAIRED('ka')],
    },
  ],
});
