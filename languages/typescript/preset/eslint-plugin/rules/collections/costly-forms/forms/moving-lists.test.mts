import { typescriptRuleTester } from '../../../../test-support/rule-tester.mts';
import { rule } from '../no-costly-collection-form.mts';
import { listAsMap, lookup, reported, silent } from './marked-cases.mts';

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
