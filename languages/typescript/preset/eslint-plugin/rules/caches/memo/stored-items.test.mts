import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from '../no-incomplete-cache-key.mts';

const HEAD = 'const items = new Map<string, any>(); ';
const KEY = 'const key = `${a}:${b}`; ';
const inFunction = (body: string) =>
  `${HEAD}export async function f(a: string, b: string, data: string, more: string) { ${KEY}${body} }`;
const known = (body: string) =>
  inFunction(`const known = items.get(key); if (known?.closed) return known; ${body}`);

const valid = (codes: readonly string[]) => codes.map((code) => ({ code }));
const invalid = (names: string, codes: readonly string[]) =>
  codes.map((code) => ({ code, errors: [{ messageId: 'cacheKey' as const, data: { names } }] }));

typescriptRuleTester().run('no-incomplete-cache-key with stored items', rule, {
  valid: valid([
    known('items.set(key, { ...known, data });'),
    known('items.set(key, { ...items.get(key), data });'),
    known('items.set(key, { ...(known ?? {}), data });'),
    known('items.set(key, known ? [...known, data] : [data]);'),
    known('items.set(key, (known ?? 0) + Number(data));'),
    known('items.set(key, Object.assign({}, known, { data }));'),
    known('items.set(key, merge(known, data));'),
    known('items.set(key, known.concat(data));'),
    known('items.set(key, known.map((item) => ({ ...item, data })));'),
    known('const count = known.count + 1; const next = { count, data }; items.set(key, next);'),
    known('const { count } = known; items.set(key, { count, data });'),
    known('let next = known; next = { ...next, data }; items.set(key, next);'),
    known('const next = await apply(known, data); items.set(key, next);'),
    inFunction(
      'let list = items.get(key); if (!list) { list = [data]; } else { list = [...list, data]; } items.set(key, list); return list;',
    ),
    inFunction(
      'const list = JSON.parse(items.get(key) ?? "[]"); items.set(key, JSON.stringify([...list, data])); return list;',
    ),
    known('if (known) { items.set(key, { ...known, data }); } else { items.set(key, { data }); }'),
    known('items.set(key, { ...known, total: known.total + rate(a, data) });'),
    known('const count = known.count + 1; items.set(key, { count, late: check(a, count, data) });'),
    known('items.set(key, append(a, known, data));'),
    'import { store } from "./store.ts"; export async function f(a: string, data: string) { const key = `item:${a}`; const known = await store.get("items", key); if (known?.closed) return known; await store.set("items", key, { ...known, data }); return known; }',
    'import { store } from "./store.ts"; export async function f(a: string, b: string) { const space = `items:${a}`; const known = await store.get(space, b); if (known) return known; const made = await load(a, b); await store.set(space, b, made); return made; }',
    'import { store } from "./store.ts"; export async function f(a: string, b: string) { const key = `item:${a}`; const known = await store.get(b, key); if (known) return known; const made = await load(a, b); await store.set(b, key, made, { ttl: 5 }); return made; }',
    'import { store } from "./store.ts"; export async function f(a: string, b: string) { const key = `item:${a}`; const known = await store.get(b, key); if (known) return known; const made = await load(a, b); await store.set("other", key, made); return made; }',
    'import { store } from "./store.ts"; export async function f(a: string, b: string) { const key = `item:${a}`; const known = await store.get(b, key); if (known) return known; await store.set(b, key); return b; }',
    'import { store } from "./store.ts"; export async function f(a: string, b: string) { const key = `item:${a}`; const known = await store.get(key); if (known) return known; await store.set(key); return b; }',
  ]),
  invalid: [
    ...invalid('`data`', [
      known(
        'const value = convert(a, b, data); items.set(key, { value, uses: (known?.uses ?? 0) + 1 });',
      ),
      known('items.set(key, { ...known, value: convert(a, b, data) });'),
      known('items.set(key, convert(a, b, data, items.get(key)));'),
      known('items.set(key, convert(a, b, data, known));'),
      known(
        'if (known) { items.set(key, { ...known, data }); } else { items.set(key, load(a, data)); }',
      ),
      known(
        'if (known) { items.set(key, { ...known, data }); } else { other.set(key, known); items.set(key, load(a, data)); }',
      ),
      known('items.set(key, known ?? (await load(a, data)));'),
      known('items.set(key, known || (await load(a, data)));'),
      known('items.set(key, known ? known : await load(a, data));'),
      known('items.set(key, { value: known?.value ?? (await load(a, data)), at: Date.now() });'),
      known('const isNew = known === undefined; items.set(key, { isNew, value: load(a, data) });'),
      known('items.set(key, { isNew: !known, value: load(a, data) });'),
      known('items.set(key, { at: known.at, items: [] }); items.set(key, load(a, data));'),
      inFunction(
        'let value = items.get(key); if (!value) { value = await load(a, data); items.set(key, value); } return value;',
      ),
      inFunction(
        'let value = items.get(key); if (!value) { value = await load(a, data); items.set(key, JSON.stringify(value)); } return value;',
      ),
      inFunction(
        'if (items.has(key)) return items.get(key); const value = load(a, data); items.set(key, value); return value;',
      ),
      inFunction(
        'if (items.has(key)) return items.get(key); items.set(key, { again: items.has(key), value: load(a, data) });',
      ),
    ]),
    ...invalid('`data`, `more`', [
      inFunction(
        'let value = items.get(key); if (!value) { value = await load(a, data); items.set(key, { value, until: Date.now() + more }); } return value;',
      ),
    ]),
    ...invalid('`c`', [
      'import { store } from "./store.ts"; export async function f(a: string, b: string, c: string) { const space = `items:${a}`; const key = `item:${b}`; const known = await store.get(space, key); if (known) return known; const made = await load(a, b, c); await store.set(space, key, made); return made; }',
      'import { store } from "./store.ts"; export async function f(a: string, c: string) { const key = `item:${a}`; const known = await store.get(key, { raw: true }); if (known) return known; const made = await load(a, c); await store.set(key, made, 5); return made; }',
      'import { store } from "./store.ts"; export async function f(a: string, c: string) { const key = `item:${a}`; const known = await store.get(key, c); if (known) return known; await store.set(key, c); return c; }',
    ]),
  ],
});
