import { typescriptRuleTester } from '../../../../test-support/rule-tester.mts';
import { silent } from '../../costly-forms/forms/test-support/marked-cases.mts';
import { rule } from '../../no-accumulating-spread.mts';

const tester = typescriptRuleTester();

tester.run('no-accumulating-spread: copies that stay short or happen once', rule, {
  valid: (
    [
      [
        'property snapshots kept',
        `export function run(state: State, users: User[], history: User[][]) { for (const u of users) { state.items = [...state.items, u]; history.push(state.items); } }`,
      ],
      [
        'handler inside a map callback',
        `export const rows = (state: State, users: User[]) => users.map((u) => ({ onClick: () => { state.items = [...state.items, u]; } }));`,
      ],
      [
        'owner moves on in the loop',
        `export function run(users: User[]) { let box = first; for (const u of users) { box.items = [...box.items, u]; box = box.next; } }`,
      ],
      [
        'owner picked from the element, alias in loop',
        `export function run(state: State, users: User[]) { for (const u of users) { const team = state.teams[u.team]; team.items = [...team.items, u]; } }`,
      ],
      [
        'property kept short by slice in one expression',
        `export function run(state: State, users: User[]) { for (const u of users) state.last = [...state.last, u].slice(-5); }`,
      ],
      [
        'property cut in place',
        `export function run(state: State, users: User[]) { for (const u of users) { state.last = [...state.last, u]; if (state.last.length > 5) state.last.shift(); } }`,
      ],
      [
        'named reducer over fixed list',
        `const add = (all: O, x: O) => ({ ...all, ...x }); export const merge = (a: O, b: O) => [a, b].reduce(add, {});`,
      ],
      [
        'named reducer over fixed list and exported for others',
        `const LAYERS = [{ a: 1 }, { b: 2 }]; const add = (all: O, x: O) => ({ ...all, ...x }); export const merged = LAYERS.reduce(add, {});`,
      ],
      [
        'nested helper resets',
        `export function run(xs: X[]) { let all: X[] = []; for (const x of xs) { if (x.start) all = []; all = add(all, x); } return all; } const add = (l: X[], x: X) => [...l, x];`,
      ],
      [
        'helper write leaves the loop',
        `export function run(xs: X[]) { let all: X[] = base(); for (const x of xs) { if (x.ok) { all = add(all, x); break; } } return all; } const add = (l: X[], x: X) => [...l, x];`,
      ],
      [
        'three turns',
        `export async function run(state: State) { for (let i = 0; i < 3; i++) { state.log = [...state.log, i]; } }`,
      ],
      [
        'let list in forEach whose const snapshot',
        `export function run(xs: X[]) { let cur: X[] = []; const all: X[][] = []; xs.forEach((x) => { cur = [...cur, x]; all.push(cur); }); return all; }`,
      ],
      [
        'item of a chain: outer field, inner loop literal',
        `export function run(state: State, xs: X[]) { for (const x of xs) { for (const k of ['a', 'b']) x.keys = [...x.keys, k]; } }`,
      ],
      [
        'computed key',
        `export function run(state: State, xs: X[]) { for (const x of xs) state[x.kind] = [...state[x.kind], x]; }`,
      ],
      [
        'computed key in the middle',
        `export function run(state: State, xs: X[]) { for (const x of xs) state.by[x.kind].items = [...state.by[x.kind].items, x]; }`,
      ],
      [
        'this in a static-like loop with owner this in object literal method',
        `export const o = { items: [], add(x: X) { this.items = [...this.items, x]; } };`,
      ],
      [
        'getter each time returns another box',
        `export function run(xs: X[]) { for (const x of xs) { cur().items = [...cur().items, x]; } }`,
      ],
      [
        'reducer passed by name shadowed',
        `const add = (l: X[], x: X) => [...l, x]; export const f = (g: G, xs: X[]) => g.reduce(xs, add);`,
      ],
      [
        'spread first of the element',
        `const pick = (acc: O, x: O) => ({ ...x, ...acc }); export const f = (xs: O[]) => xs.map((x) => pick({}, x));`,
      ],
      [
        'redirect options with optional fixed keys',
        `const next = (o: Opts, get: boolean) => ({ ...o, redirect: 'manual', ...(get ? { method: 'GET' } : {}) }); export async function go(u: string, o: Opts) { let opts = o; for (;;) { const r = await fetch(u, opts); if (r.ok) return r; opts = next(opts, r.status === 303); } }`,
      ],
      [
        'fold of events with optional fixed keys',
        `const fold = (s: State, e: Ev) => ({ ...s, open: true, ...(e.name !== undefined && { name: e.name }) }); export const state = (es: Ev[]) => es.reduce(fold, start);`,
      ],
      [
        'replaces an entry that is there',
        `const bump = (o: O, k: string) => ({ ...o, [k]: fix(o[k]) }); export function all(o: O, ks: string[]) { let out = o; for (const k of ks) out = bump(out, k); return out; }`,
      ],
      [
        'handler made for each row',
        `export const rows = (xs: X[], save: Save) => { let data = {}; return xs.map((x) => ({ onChange: (part: P) => { data = { ...data, ...part }; save(data); } })); };`,
      ],
      [
        'handler inside a loop',
        `export function wire(xs: X[], save: Save) { let list: P[] = []; for (const x of xs) x.on('change', (p: P) => { list = [...list, p]; save(list); }); }`,
      ],
      [
        'one key of the loop',
        `export function patch(n: S, p: S) { for (const [name, v] of Object.entries(p)) { if (name === 'content') { n.content = { ...n.content, ...v }; continue; } use(name, v); } }`,
      ],
      [
        'key stays the same on every turn',
        `export function hook(name: string, h: Hook, st: St) { h.keys.forEach((k) => { check(k); st.hooks = { ...st.hooks, [name]: h }; }); }`,
      ],
      [
        'live property of the document',
        `export function show(sheets: CSSStyleSheet[]) { for (const s of sheets) { document.adoptedStyleSheets = [...document.adoptedStyleSheets, s]; paint(); } }`,
      ],
    ] as const
  ).map(([name, code]) => silent(name, code)),
  invalid: [
    {
      name: 'return after the write in a map callback',
      code: `export function run(state: State, users: User[]) { return users.map((user) => { state.items = [...state.items, user]; return user.id; }); }`,
      errors: [{ messageId: 'loopProperty' }],
    },
    {
      name: 'return in forEach callback',
      code: `export function run(state: State, users: User[]) { users.forEach((user) => { state.items = [...state.items, user]; return; }); }`,
      errors: [{ messageId: 'loopProperty' }],
    },
    {
      name: 'break ends only the inner loop',
      code: `export function run(state: State, users: User[]) { for (const u of users) { for (const r of u.roles) { if (r.on) { state.items = [...state.items, r]; break; } } } }`,
      errors: [{ messageId: 'loopProperty' }],
    },
    {
      name: 'helper method call form with index loop',
      code: `export function run(xs: X[]) { let all: X[] = []; let i = 0; while (i < xs.length) { all = add(all, xs[i]); i += 1; } return all; } const add = (l: X[], x: X) => [...l, x];`,
      errors: [{ messageId: 'loopArray' }],
    },
    {
      name: 'spread page after page large bound',
      code: `export async function all(get: Get) { let tags: T[] = []; for (let page = 1; page < 10000; page++) { const r = await get(page); tags = [...tags, ...r.items]; if (!r.more) break; } return tags; }`,
      errors: [{ messageId: 'loopArray' }],
    },
    {
      name: 'a reducer by name that adds a computed key',
      code: `const step = (s: O, x: O) => ({ ...s, [x.id]: x }); export const byId = (xs: O[]) => xs.reduce(step, {});`,
      errors: [{ messageId: 'reduceObject' }],
    },
  ],
});
