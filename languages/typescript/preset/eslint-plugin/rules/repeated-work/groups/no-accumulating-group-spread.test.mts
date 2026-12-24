import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from './no-accumulating-group-spread.mts';

const tester = typescriptRuleTester();
const cases = (block: string) => block.trim().split('\n\n');

const COPIED = (target: string, key: string) => ({
  messageId: 'groupCopied',
  data: { target, key },
});

const EXPECTED = [
  [COPIED('groups', 'x.k')],
  [COPIED('groups', 'key(x)')],
  [COPIED('groups', 'x.k')],
  [COPIED('o', 'x.k')],
  [COPIED('groups', 'x.k')],
];

tester.run('no-accumulating-group-spread', rule, {
  valid: cases(`
export function f(xs: Row[], groups: Map<string, Row[]>) { for (const x of xs) { const group = groups.get(x.k);
  if (group) group.push(x); else groups.set(x.k, [x]); } }

export function f(xs: Row[], groups: Map<string, Row[]>, defaults: Row[]) { for (const x of xs) {
  groups.set(x.k, [...defaults, x]); } }

export function f(x: Row, groups: Map<string, Row[]>) { groups.set(x.k, [...(groups.get(x.k) ?? []), x]); }

export function f(xs: Row[], groups: Map<string, Row[]>) { for (const x of xs) {
  groups.set(x.k, [...(groups.get(x.other) ?? []), x]); } }

export function f(xs: Row[], a: Map<string, Row[]>, b: Map<string, Row[]>) { for (const x of xs) {
  a.set(x.k, [...(b.get(x.k) ?? []), x]); } }

export function f(groups: Map<string, string[]>) { for (const k of ["a", "b"]) {
  groups.set(k, [...(groups.get(k) ?? []), k]); } }

export function f(groups: Map<string, string[]>) { ["a", "b"].forEach((k) => {
  groups.set(k, [...(groups.get(k) ?? []), k]); }); }

export function f(xs: Row[], groups: Map<string, Row[]>) { for (const x of xs) {
  groups.set(x.k, [x, ...(groups.get(x.k) ?? [])]); } }

export function f(xs: Row[], groups: Map<string, Row[]>) { for (const x of xs) {
  groups.set(x.k, [...(groups.get(x.k) ?? [x]), x]); } }

export function f(xs: Row[], o: Record<string, Row[]>) { for (const x of xs) { o[x.k] = [...(o[x.j] ?? []), x]; } }

export function f(xs: Row[], o: Record<string, Row[]>) { for (const x of xs) { o[x.k] ||= [...(o[x.k] ?? []), x]; } }

export function f(xs: Row[], groups: Map<string, Row[]>, cache: Row[]) { for (const x of xs) {
  groups.set(x.k, [...(cache ?? []), x]); } }

export function f(xs: Row[], groups: Map<string, Row[]>) { for (const x of xs) {
  groups.set(x.k, [...(groups.get(x.k, 1) ?? []), x]); } }

export function f(xs: Row[], groups: Map<string, Row[]>) { for (const x of xs) {
  groups.set(x.k, [...(groups.read(x.k) ?? []), x]); } }

export function f(xs: Row[], groups: Map<string, Row[]>) { for (const x of xs) {
  const copy = [...(groups.get(x.k) ?? []), x]; use(copy); } }
declare function use(rows: Row[]): void;

export function f(xs: Row[], groups: Map<string, Row[]>, store: Store) { for (const x of xs) {
  store.put(x.k, [...(groups.get(x.k) ?? []), x]); } }
interface Store { put(key: string, rows: Row[]): void }
`),
  invalid: cases(`
export function f(xs: Row[], groups: Map<string, Row[]>) { for (const x of xs) {
  groups.set(x.k, [...(groups.get(x.k) ?? []), x] as Row[]); } }

export function f(xs: Row[], groups: Map<string, Row[]>) { for (const x of xs) {
  groups.set(key(x), [...(groups.get(key(x)) ?? []), x]); } }

export function f(xs: Row[], groups: Map<string, Row[]>) {
  xs.forEach((x) => groups.set(x.k, [...(groups.get(x.k) || []), ...x.items])); }

export function f(xs: Row[], o: Record<string, Row[]>) { for (const x of xs) { o[x.k] = [...(o[x.k] ?? []), x]; } }

export function f(xs: Row[], groups: Map<string, Row[]>) { let i = 0; while (i < xs.length) { const x = xs[i++]!;
  groups.set(x.k, [...(groups.get(x.k)! ?? []), x]); } }
`).map((code, index) => ({ code, errors: EXPECTED[index] ?? [] })),
});

const MERGE = 'out.set(name, [...(out.get(name) ?? []), ...rows]);';
const READ = 'type Index = Map<string, Row[]>; const read: (root: string) => Index = load;';

tester.run('no-accumulating-group-spread once for each key of a Map', rule, {
  valid: [
    `function read(): Map<string, Row[]> { return load(); } export function f(out: Map<string, Row[]>) { for (const [name, rows] of read()) { ${MERGE} } }`,
    `const read = (): Map<string, Row[]> => load(); export function f(out: Map<string, Row[]>) { for (const [name, rows] of read()) { ${MERGE} } }`,
    `${READ} export function f(out: Index) { for (const [name, rows] of read('a')) { ${MERGE} } }`,
    `export function f(out: Map<string, Row[]>, more: ReadonlyMap<string, Row[]>) { for (const [name, rows] of more) { ${MERGE} } }`,
    `export function f(out: Map<string, Row[]>) { const more = new Map<string, Row[]>(); more.forEach((rows, name) => { ${MERGE} }); }`,
    `export function f(all: Map<string, Row[]>[]) { for (const more of all) { const out = new Map<string, Row[]>(); for (const [name, rows] of new Map(more)) { ${MERGE} } } }`,
  ],
  invalid: [
    `export function f(out: Map<string, Row[]>, more: [string, Row[]][]) { for (const [name, rows] of more) { ${MERGE} } }`,
    `export function f(out: Map<string, Row[]>, all: Map<string, Row[]>[]) { for (const more of all) { for (const [name, rows] of more) { ${MERGE} } } }`,
    ...[
      'let name; for ([name, rows] of more)',
      'for (const [name, rows] of load())',
      'for (const [name, rows] of store.load())',
      'for (const [name, rows] of parts())',
      'for (const [name, rows] of plain())',
      'for (const [name, rows] of deep)',
      'const { all } = more; for (const [name, rows] of all)',
      'for (const name of more)',
      'for (const [name, rows] of rows())',
      'for (const [name, rows] of more())',
      'for (const [name, rows] of Shapes())',
      'for (const [name, rows] of shaped)',
    ].map(
      (loop) =>
        `type A = Map<string, Row[]>; type B = A; type C = B; type D = C; type E = D; const parts = function () {}; const plain = () => load(); const [load] = parts; interface Shape { size: number } class Shapes {} export function f(out: A, rows: Row[], shaped: Shape, deep: E, more: A) { ${loop} { ${MERGE} } }`,
    ),
    `export function f(out: Map<string, Row[]>, more: Map<string, Row[]>) { more.forEach(([name, rows]) => { ${MERGE} }); }`,
    `export function f(out: Map<string, Row[]>, more: Row[]) { more.map((rows, name) => { ${MERGE} }); }`,
    {
      code: `export function f(all: { out: Map<string, Row[]> }, more: Map<string, Row[]>) { for (const [name, rows] of more) { all.${MERGE.replace('out.get', 'all.out.get')} } }`,
      errors: [COPIED('all.out', 'name')],
    },
    `export function f(out: Map<string, Row[]>, more: Map<string, Row[]>) { for (const [id, rows] of more) { const name = id.slice(1); ${MERGE} } }`,
  ].map((test) =>
    typeof test === 'string' ? { code: test, errors: [COPIED('out', 'name')] } : test,
  ),
});
