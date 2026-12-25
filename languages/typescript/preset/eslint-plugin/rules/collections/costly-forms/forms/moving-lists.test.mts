import { typescriptRuleTester } from '../../../../test-support/rule-tester.mts';
import { rule } from '../no-costly-collection-form.mts';
import { listAsMap, lookup, reported, silent } from './test-support/marked-cases.mts';

const tester = typescriptRuleTester();

tester.run('no-costly-collection-form: a list or a key that changes meanwhile', rule, {
  valid: [
    silent(
      'the found item gets another key',
      `export function f(xs: X[], rows: Row[]) { for (const x of xs) { const r = rows.find((q) => q.id === x.from); if (r) r.id = x.to; } }`,
    ),
    silent(
      'the loop moves matches to another key',
      `export function f(xs: X[], rows: Row[]) { for (const x of xs) { for (const r of rows) { if (r.owner === x.from) { r.owner = x.to; } } } }`,
    ),
    silent(
      'each item is claimed once',
      `export function f(xs: X[], rows: Row[]) { for (const x of xs) { const r = rows.find((q) => q.id === x.id && q.used === x.off); if (r) r.used = true; } }`,
    ),
    silent(
      'the compared value moves on by itself',
      `export function f(xs: X[], rows: Row[], it: It) { for (const x of xs) use(rows.find((r) => r.id === it.next(x))); }`,
    ),
    silent(
      'a rename changes the searched key',
      `export function f(mods: Mod[]) { mods.forEach((mod) => { const same = mods.filter((m) => m.name === mod.name); if (same.length > 1) mod.name = dash(mod.name); }); }`,
    ),
    silent(
      'a polling loop waits for the same item',
      `export async function wait(state: State, id: string) { while (!state.done) { await sleep(100); const job = state.jobs.find((j) => j.id === id); if (job) use(job); } }`,
    ),
    silent(
      'a polling loop asks for a fixed key',
      `export async function w(n: N, id: string) { while (Date.now() < end()) { if ((n.requests ?? []).some((r) => r.id === id)) return true; await delay(50); } return false; }`,
    ),
    silent(
      'a position is handed to a wait',
      `export async function f(doc: Doc, note: Note, ops: Op[]) { for (const op of ops) { const at = note.children.findIndex((c) => c.id === op.id); await doc.replace(note.id, at, op); } }`,
    ),
    silent(
      'a click handler of each row',
      `export const T = ({ rows, users }: P) => rows.map((r) => show({ onClick: () => { const u = users.find((x) => x.id === r.userId); open(u); } }));`,
    ),
    silent(
      'a handler that reads a property list',
      `export const T = ({ rows, input }: P) => rows.map((r) => show({ onClick: () => { open(input.users.find((x) => x.id === r.userId)); } }));`,
    ),
    silent(
      'a destructured name adds to the list',
      `export function sync(input: Input, events: Ev[]) { const { users } = input;
 for (const e of events) { if (!input.users.some((u) => u.id === e.userId)) users.push(load(e)); } }`,
    ),
    silent(
      'a shallow copy adds to the list',
      `export function sync(input: Input, events: Ev[]) { const copy = { ...input };
 for (const e of events) { if (!input.users.some((u) => u.id === e.userId)) copy.users.push(load(e)); } }`,
    ),
    silent(
      'the key is a constant of the file',
      `const PUBLIC = 'public'; export function f(names: string[], m: M) { for (const n of names) { for (const c of m.all) { if (c.visibility === PUBLIC) add(n, c); } } }`,
    ),
    silent(
      'two flags are compared',
      `export function f(as: A[], bs: B[]) { for (const a of as) { for (const b of bs) { if (a.ok !== b.ok) continue; pair(a, b); } } }`,
    ),
    silent(
      'a position kept in a variable to find repeats',
      `export function f(zones: Z[]) { zones.forEach((z, index) => { const first = zones.findIndex((o) => o.id === z.id); if (first !== index) warn(z); }); }`,
    ),
    silent(
      'a spread may replace the key',
      `export function f(xs: X[]) { const out: O[] = []; for (const x of xs) { if (!out.some((q) => q.id === x.id)) out.push({ id: x.id, ...x.extra }); } return out; }`,
    ),
    silent(
      'a write to the key of the found item',
      `export function f(orders: Order[]) {
  const users = load();
  for (const o of orders) {
    const user = users.find((u) => u.id === o.userId);
    if (user) user.id = makeId(o);
  }
}`,
    ),
  ],
  invalid: [
    reported(
      'an inner loop before the outer one returns',
      `export function attempt(orders: Order[], users: User[]) { while (true) { const out = []; for (const o of orders) { out.push(«users.find((u) => u.id === o.userId)); } return out; } }`,
      lookup('users', 'find', 'id'),
    ),
    reported(
      'an inner loop before a throw',
      `export function check(groups: Group[], users: User[]) { for (const g of groups) { if (g.bad) { const names = []; for (const o of g.orders) { names.push(«users.find((u) => u.id === o.userId)); } throw new Error(names.join()); } } }`,
      lookup('users', 'find', 'id'),
    ),
    reported(
      'a search returned from a closure kept per element',
      `export function tasks(orders: Order[], users: User[]) { const jobs = []; for (const o of orders) { jobs.push(limit(async () => { const x = await load(o); return «users.find((u) => u.id === x.userId); })); } return Promise.all(jobs); }`,
      lookup('users', 'find', 'id'),
    ),
    reported(
      'a replace callback in a while loop',
      `export function f(text: string, env: E[]) { let out = text; while (/x/.test(out)) { out = out.replace(/x/g, (key) => { const e = «env.find((v) => v.key === key); if (e) return e.value; return key; }); } return out; }`,
      lookup('env', 'find', 'key'),
    ),
    reported(
      'a found group that is made when it is missing',
      `export function f(xs: X[]) { const all: G[] = []; for (const x of xs) { let g = «all.find((q) => q.kind === x.kind); if (!g) { g = { kind: x.kind, xs: [] }; all.push(g); } g.xs.push(x); } return all; }`,
      listAsMap('all', 'kind'),
    ),
  ],
});

tester.run('no-costly-collection-form: only a change that reaches the searched list', rule, {
  valid: [
    silent(
      'the found item gets the key',
      `export function f(orders: O[], users: U[]) { for (const o of orders) { const u = users.find((x) => x.name === o.userName); if (u) u.name = o.newName; } }`,
    ),
    silent(
      'an item gets the key through another walk',
      `export function f(orders: O[], users: U[]) { for (const o of orders) { const u = users.find((x) => x.rank === o.rank); use(u); for (const v of users) v.rank++; } }`,
    ),
    silent(
      'the found item is assigned a new key',
      `export function f(orders: O[], users: U[]) { for (const o of orders) { const u = users.find((x) => x.name === o.userName); if (u) Object.assign(u, { name: o.newName }); } }`,
    ),
    silent(
      'the key is taken from a queue',
      `export function f(queue: string[], files: F[]) { while (queue.length) { const x = files.find((y) => y.name === queue.shift()); use(x); } }`,
    ),
    silent(
      'an endless loop polls',
      `export async function f(s: S, id: string) { for (;;) { const u = s.users.find((x) => x.id === id); if (u) return u; await sleep(10); } }`,
    ),
    silent(
      'a counted loop polls',
      `export async function f(s: S, id: string) { for (let i = 0; i < tries(); i++) { const u = s.users.find((x) => x.id === id); if (u) return u; await sleep(10); } }`,
    ),
    silent(
      'only flags are compared',
      `export function f(rows: R[], us: U[]) { return rows.map((r) => us.filter((u) => u.isActive === r.isActive)); }`,
    ),
    silent(
      'the first of equal items kept in a variable',
      `export function f(rows: R[]) { return rows.filter((r, i) => { const at = rows.findIndex((u) => u.id === r.id); return at === i; }); }`,
    ),
    silent(
      'the list items are renamed in their own walk',
      `export function f(rows: R[], us: U[]) { for (const r of rows) { const u = us.find((x) => x.id === r.userId); us.forEach((v) => { v.id = next(v); }); use(u); } }`,
    ),
  ],
  invalid: [
    {
      name: 'another object gets a property named like the key',
      code: `export function f(orders: O[], users: U[]) { const out: any[] = []; for (const o of orders) { const u = users.find((x) => x.id === o.userId); const row: any = {}; row.id = o.id; row.name = u?.name; out.push(row); } return out; }`,
      errors: 1,
    },
    {
      name: 'the walked item of another list gets the key',
      code: `export function f(orders: O[], users: U[]) { for (const o of orders) { const u = users.find((x) => x.name === o.userName); o.name = u?.title; } }`,
      errors: 1,
    },
    {
      name: 'a field of the class has the name of the key',
      code: `export class A { name = ''; f(orders: O[], users: U[]) { for (const o of orders) { this.name = o.label; const u = users.find((x) => x.name === o.userName); show(u); } } }`,
      errors: 1,
    },
    {
      name: 'the last path segment is the key',
      code: `export function f(paths: string[], files: F[]) { return paths.map((p) => files.find((x) => x.name === p.split('/').pop())); }`,
      errors: 1,
    },
    {
      name: 'a method of the element is called next',
      code: `export function f(ps: P[], files: F[]) { return ps.map((p) => files.find((y) => y.name === p.next().name)); }`,
      errors: 1,
    },
    {
      name: 'an id and a flag are compared',
      code: `export function f(rows: R[], us: U[]) { return rows.map((r) => us.find((u) => u.id === r.userId && u.isActive === r.isActive)); }`,
      errors: 1,
    },
    {
      name: 'a position in another list',
      code: `export function f(rows: R[], us: U[]) { return rows.map((r, i) => { const at = us.findIndex((u) => u.id === r.userId); return at !== i; }); }`,
      errors: 1,
    },
    {
      name: 'a spread that cannot hold the key',
      code: `export function f(rows: R[]) { const out: any[] = []; for (const r of rows) { const e = out.find((x) => x.id === r.id); if (e) e.n++; else out.push({ id: r.id, ...(r.at ? { at: r.at } : {}) }); } return out; }`,
      errors: 1,
    },
    {
      name: 'the walked item loses its id',
      code: `export function f(rows: R[], us: U[]) { for (const r of rows) { const u = us.find((x) => x.id === r.id); r.userId = r.id; delete r.id; use(u, r); } }`,
      errors: 1,
    },
    {
      name: 'a result object gets the id',
      code: `export function f(rows: R[], us: U[]) { return rows.map((r) => { const u = us.find((x) => x.id === r.userId); const o = new Row(); o.id = r.id; o.user = u; return o; }); }`,
      errors: 1,
    },
  ],
});
