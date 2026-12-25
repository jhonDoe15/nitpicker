import { typescriptRuleTester } from '../../../../test-support/rule-tester.mts';
import { rule } from '../../no-accumulating-spread.mts';

const tester = typescriptRuleTester();

tester.run('no-accumulating-spread: what the second review found', rule, {
  valid: [
    {
      name: 'one name only',
      code: `export function f(o: S, names: string[]) { for (const name of names) { if (name === 'content') { o.last = { ...o.last, content: name }; } } }`,
    },
    {
      name: 'helper replaces a value',
      code: `const fix = (o: any, k: string) => ({ ...o, [k]: norm(o[k]) }); export function f(ks: string[], o: any) { for (const k of ks) o = fix(o, k); return o; }`,
    },
    {
      name: 'own method writes',
      code: `export class A { items: X[] = []; f(xs: X[]) { for (const x of xs) { this.items = [...this.items, x]; if (this.items.length > 9) this.flush(); } } flush() { send(this.items); this.items = []; } }`,
    },
    {
      name: 'return after the write, plain loop',
      code: `export function f(st: S, xs: X[]) { for (const x of xs) { if (x.ok) { st.items = [...st.items, x]; return; } } }`,
    },
    {
      name: 'key is the same in every loop',
      code: `export function f(v: S, id: string, rows: R[]) { for (const row of rows) { v.last = { ...v.last, [id]: row.key }; } }`,
    },
    {
      name: 'old value held in a const',
      code: `const put = (o: any, k: string): any => { const c = o[k]; return { ...o, [k]: norm(c) }; }; export function f(ks: string[], o: any) { for (const k of ks) o = put(o, k); return o; }`,
    },
  ],
  invalid: [
    {
      name: 'filter by kind then append',
      code: `export function f(xs: X[]) { let out: X[] = []; xs.forEach((x) => { if (x.kind === 'text') { out = [...out, x]; } }); return out; }`,
      errors: [{ messageId: 'loopArray' }],
    },
    {
      name: 'field append for one kind',
      code: `export function f(st: S, xs: X[]) { for (const x of xs) { if (x.kind === 'text') { st.items = [...st.items, x]; } } }`,
      errors: [{ messageId: 'loopProperty' }],
    },
    {
      name: 'by key for one kind',
      code: `export function f(xs: X[]) { let out: any = {}; xs.forEach((x) => { if (x.kind === 'text') { out = { ...out, [x.id]: x }; } }); return out; }`,
      errors: [{ messageId: 'loopObject' }],
    },
    {
      name: 'helper adds a list entry',
      code: `const add = (o: any, x: X) => ({ ...o, [x.id]: x }); export function f(xs: X[]) { let o = {}; for (const x of xs) o = add(o, x); return o; }`,
      errors: [{ messageId: 'loopObject' }],
    },
    {
      name: 'reducer by name with grouped value',
      code: `const by = (o: any, x: X) => ({ ...o, [x.id]: [...(o[x.id] ?? []), x] }); export const f = (xs: X[]) => xs.reduce(by, {});`,
      errors: [{ messageId: 'reduceObject' }],
    },
    {
      name: 'inline reducer grouped value',
      code: `export const f = (xs: X[]) => xs.reduce((o: any, x) => ({ ...o, [x.id]: [...(o[x.id] ?? []), x] }), {});`,
      errors: [{ messageId: 'reduceObject' }],
    },
    {
      name: 'length compared, nothing cut',
      code: `export function f(st: S, xs: X[]) { for (const x of xs) { st.items = [...st.items, x]; if (st.items.length > max) warn(); } }`,
      errors: [{ messageId: 'loopProperty' }],
    },
    {
      name: 'own method only reads',
      code: `export class A { items: X[] = []; f(xs: X[]) { for (const x of xs) { this.items = [...this.items, x]; this.show(); } } show() { send(this.items); } }`,
      errors: [{ messageId: 'loopProperty' }],
    },
    {
      name: 'list handed to an unrelated push',
      code: `export function f(st: S, xs: X[]) { for (const x of xs) { st.items = [...st.items, x]; log.push(st.items.length); } }`,
      errors: [{ messageId: 'loopProperty' }],
    },
    {
      name: 'return after the write, callback',
      code: `export function f(st: S, xs: X[]) { xs.forEach((x) => { if (x.ok) { st.items = [...st.items, x]; return; } other(x); }); }`,
      errors: [{ messageId: 'loopProperty' }],
    },
    {
      name: 'long literal bound',
      code: `export function f(st: S) { for (let i = 0; i < 100000; i++) { st.items = [...st.items, i]; } }`,
      errors: [{ messageId: 'loopProperty' }],
    },
    {
      name: 'type test of the element is not one key',
      code: `export function f(r: S, xs: X[]) { for (const x of xs) { if (typeof x === 'object') { r.json = { ...r.json, [x.id]: x }; } } }`,
      errors: [{ messageId: 'loopProperty' }],
    },
    {
      name: 'immediately called function in a map callback',
      code: `export function f(xs: X[]) { let all: S[] = []; return Promise.all(xs.map((x) => { return (async () => { const y = await load(x); all = [...all, y]; })(); })); }`,
      errors: [{ messageId: 'loopArray' }],
    },
    {
      name: 'key moves with the outer loop',
      code: `export function f(v: S, rows: R[]) { for (const row of rows) { for (const run of row.runs) { if (run.on) v.last = { ...v.last, [row.id]: run.key }; } } }`,
      errors: [{ messageId: 'loopProperty' }],
    },
    {
      name: 'map filled by key before the reduce',
      code: `export function f(xs: X[]) { const m: any = {}; for (const x of xs) m[x.id] = x; return Object.keys(m).reduce((o, k) => ({ ...o, [k]: use(m[k]) }), {}); }`,
      errors: [{ messageId: 'reduceObject' }],
    },
    {
      name: 'key held in a const, plain forEach',
      code: `export function f(t: S, d: string, xs: X[]) { xs.forEach((x) => { const p = d + x.name; t.files = { ...t.files, [p]: undefined, ...x.more }; }); }`,
      errors: [{ messageId: 'loopProperty' }],
    },
    {
      name: 'same with lodash map',
      code: `import _ from 'lodash'; export function f(t: S, d: string, xs: any) { _.map(xs, (v: X, name) => { const p = d + name; t.files = { ...t.files, [p]: undefined, ...v.more }; }); }`,
      errors: [{ messageId: 'loopProperty' }],
    },
    {
      name: 'two loops, key from the outer element',
      code: `export function f(t: S, xs: X[]) { for (const x of xs) x.runs.forEach((r) => { t.last = { ...t.last, [x.id]: r.key }; }); }`,
      errors: [{ messageId: 'loopProperty' }],
    },
    {
      name: 'sibling branch sets one entry',
      code: `export function f(t: S, xs: X[]) { xs.forEach((x) => { const p = x.name; if (x.leaf) { t.files[p] = x; } else { t.files = { ...t.files, [p]: undefined, ...x.more }; } }); }`,
      errors: [{ messageId: 'loopProperty' }],
    },
    {
      name: 'type test in the other branch',
      code: `export function f(t: S, xs: X[]) { xs.forEach((x) => { const p = x.name; if (typeof x === 'string') { note(p); } else { t.files = { ...t.files, [p]: undefined, ...x.more }; } }); }`,
      errors: [{ messageId: 'loopProperty' }],
    },
    {
      name: 'own recursive method that writes its own object',
      code: `export class A { diff(xs: X[]) { const t: any = { files: {} }; xs.forEach((x) => { const p = x.name; const s = this.diff(x.more); t.files = { ...t.files, [p]: undefined, ...s.files }; }); return t; } }`,
      errors: [{ messageId: 'loopProperty' }],
    },
  ],
});
