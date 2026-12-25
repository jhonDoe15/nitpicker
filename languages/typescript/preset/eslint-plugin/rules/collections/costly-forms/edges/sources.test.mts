import { typescriptRuleTester } from '../../../../test-support/rule-tester.mts';
import { rule } from '../no-costly-collection-form.mts';
import { silent } from '../forms/test-support/marked-cases.mts';

const tester = typescriptRuleTester();

tester.run('no-costly-collection-form: edge sources', rule, {
  valid: [
    {
      name: 'a list handed to a constructor',
      code: `function f(rows: R[], s: S) { new W(s.users); return rows.map((r) => s.users.find((u)
=> u.id === r.id)); }`,
    },
    {
      name: 'a list handed to a computed Object method',
      code: `function f(rows: R[], s: S) { Object[k](s.users); return rows.map((r) => s.users.find((u)
=> u.id === r.id)); }`,
    },
    {
      name: 'a list put into an array that is handed on',
      code: `function f(rows: R[], s: S) { use([s.users]); return rows.map((r) => s.users.find((u)
=> u.id === r.id)); }`,
    },
    {
      name: 'a list put into an object that is handed on',
      code: `function f(rows: R[], s: S) { use({ list: s.users }); return rows.map((r) => s.users.find((u)
=> u.id === r.id)); }`,
    },
    {
      name: 'a computed method of the list',
      code: `function f(rows: R[], s: S) { s.users[k](); return rows.map((r) => s.users.find((u) => u.id === r.id)); }`,
    },
    {
      name: 'a computed property of the owner is written',
      code: `function f(rows: R[], s: S) { s[k] = v; return rows.map((r) => s.users.find((u) => u.id === r.id)); }`,
    },
    {
      name: 'another name reads another property',
      code: `function f(rows: R[], s: S) { const copy = s; use(copy.other); return rows.map((r) => s.users.find((u)
=> u.id === r.id)); }`,
    },
    {
      name: 'a shallow copy adds to the list',
      code: `function f(rows: R[], s: S) { const all = { ...s }; all.users.push(x); return rows.map((r)
=> s.users.find((u) => u.id === r.id)); }`,
    },
  ],
  invalid: [
    {
      name: 'a list named as a hook dependency',
      code: `function f(rows: R[], s: S) { useMemo(() => 1, [s.users]); return rows.map((r) => s.users.find((u)
=> u.id === r.id)); }`,
      errors: [{ messageId: 'lookupInLoop' }],
    },
    {
      name: 'a list used as a computed key',
      code: `function f(rows: R[], s: S) { const o = { [s.users]: 1 }; return rows.map((r) => s.users.find((u)
=> u.id === r.id)); }`,
      errors: [{ messageId: 'lookupInLoop' }],
    },
    {
      name: 'a list read deeply',
      code: `function f(rows: R[], s: S) { use(s.users[0].name.length); return rows.map((r) => s.users.find((u)
=> u.id === r.id)); }`,
      errors: [{ messageId: 'lookupInLoop' }],
    },
  ],
});

tester.run('no-costly-collection-form: lists written out in the file', rule, {
  valid: [
    silent(
      'the values of a constant object',
      `const STATES = { open: { id: 'o', label: 'Open' }, paid: { id: 'p', label: 'Paid' } } as const;
export const labels = (orders: Order[]) => orders.map((o) => Object.values(STATES).find((s)
=> s.id === o.state)?.label);`,
    ),
    silent(
      'a list inside a constant object',
      `const CONFIG = { columns: [{ id: 'a', w: 1 }, { id: 'b', w: 2 }] };
export const widths = (cells: Cell[]) => cells.map((c) => CONFIG.columns.find((k) => k.id === c.col)?.w);`,
    ),
    silent(
      'a private field',
      `export class Wizard { private readonly steps = [{ id: 'a' }, { id: 'b' }]; names(xs: X[])
{ return xs.map((x) => this.steps.find((s) => s.id === x.step)); } }`,
    ),
    silent(
      'keys mapped from a written out list',
      `const STATUSES = [{ key: 'open' }, { key: 'paid' }]; const KEYS = STATUSES.map((s) => s.key);
export const known = (orders: Order[]) => orders.filter((o) => KEYS.includes(o.status));`,
    ),
    silent(
      'a filtered written out list',
      `const STATUSES = [{ key: 'open', on: true }, { key: 'paid', on: false }]; const ACTIVE = STATUSES.filter((s)
=> s.on);
export const known = (orders: Order[]) => orders.map((o) => ACTIVE.find((s) => s.key === o.status));`,
    ),
    silent(
      'the values of an enum',
      `enum Kind { A = 'a', B = 'b' }
const KINDS = Object.values(Kind).map((k) => k.toString());
export const known = (orders: Order[]) => orders.filter((o) => KINDS.includes(o.kind));`,
    ),
    silent(
      'a loop over the values of a constant object',
      `const MAP = { a: 1, b: 2 };
export function f(rows: Row[]) { for (const row of rows) for (const e of Object.values(MAP)) { if (e.id === row.id)
use(e); } }`,
    ),
    silent(
      'a loop over the keys of a constant object',
      `const L = { a: 1, b: 2 };
export const f = (rows: Row[]) => Object.keys(L).map((k) => rows.find((r) => r.id === k));`,
    ),
    silent(
      'a loop over a mapped written out list',
      `const TABS = ['a', 'b'];
export const f = (rows: Row[]) => TABS.filter((t) => on(t)).map((t) => rows.find((r) => r.id === t));`,
    ),
    silent(
      'a loop over three made up turns',
      `export const f = (rows: Row[]) => Array.from({ length: 3 }).map((_, i) => rows.find((r) => r.rank === i));`,
    ),
    silent(
      'a loop over the entries of a written out list',
      `const TABS = ['a', 'b'];
export function f(rows: Row[]) { for (const [i, t] of TABS.entries()) use(i, rows.find((r) => r.id === t)); }`,
    ),
    silent(
      'either of two written out lists',
      `export const f = (xs: X[], big: boolean) => { const cols = big ? [{ id: 'a' }, { id: 'b' }] : [{ id: 'a' }];
return xs.map((x) => cols.find((c) => c.id === x.id)); };`,
    ),
    silent(
      'a written out list kept by useMemo',
      `export function M({ keys }: P) { const ITEMS = useMemo(()
=> [{ key: 'a', run: go }, { key: 'b', run: stop }], []); return keys.map((k) => ITEMS.find((i) => i.key === k)); }`,
    ),
    silent(
      'a hash private field',
      `class A { #kinds = [{ id: 'a' }, { id: 'b' }]; f(xs: X[]) { for (const x of xs) for (const k of this.#kinds)
{ if (k.id === x.id) use(k); } } }`,
    ),
  ],
  invalid: [],
});
