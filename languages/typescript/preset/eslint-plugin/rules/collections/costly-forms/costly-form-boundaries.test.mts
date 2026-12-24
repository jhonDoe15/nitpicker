import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from './no-costly-collection-form.mts';

const tester = typescriptRuleTester();

const SET = (name: string, method: string) => ({
  messageId: 'arrayAsSet',
  data: { name, method },
});
const MAP = (name: string, method: string, key: string) => ({
  messageId: 'lookupInLoop',
  data: { name, method, key },
});
const GROUP = (name: string, key: string) => ({ messageId: 'groupInLoop', data: { name, key } });
const SCAN = (name: string, method: string, value: string) => ({
  messageId: 'scanInLoop',
  data: { name, method, value },
});
const SORT = (method: string) => ({ messageId: 'sortForExtreme', data: { method } });

const LOAD = 'const rows = load(); ';

tester.run('no-costly-collection-form boundaries', rule, {
  valid: [
    'const ids = []; for (const r of rows) { if (!ids.some(({ id }) => id === r)) ids.push(r); }',
    'const ids = []; for (const r of rows) { if (!ids.some((id) => id.key === r)) ids.push(r); }',
    `${LOAD}for (const e of events) { rows.find((r) => r[field] === e.id); }`,
    `${LOAD}for (const e of events) { rows.find(isWanted); }`,
    `${LOAD}for (const e of events) { rows.find((r) => { return; }); }`,
    `${LOAD}for (const e of events) { rows.find((r) => { log(r); return r.id === e.id; }); }`,
    'for (const e of events) { globalRows.find((r) => r.id === e.id); }',
    'for (const e of events) { getRows().find((r) => r.id === e.id); }',
    'class Bus { #rows = load(); reset() { this.#rows = []; } async run(es) { for (const e of es) { await save(e); this.#rows.find((r) => r.id === e); } } }',
    'class Bus { #rows = load(); reset() { this.#rows = []; } run(es) { for (const e of es) { this.tick(); this.#rows.find((r) => r.id === e); } } }',
    'class Bus { #rows = load(); reset() { this.#rows = []; } run(es, done) { for (const e of es) { done(e); this.#rows.find((r) => r.id === e); } } }',
    'class Bus { #rows = load(); reset() { this.#rows = []; } run(es, hooks) { for (const e of es) { hooks.done(e); this.#rows.find((r) => r.id === e); } } }',
    'class Bus { #rows = load(); reset() { this.#rows = []; } run(es) { for (const e of es) { notify(this); this.#rows.find((r) => r.id === e); } } }',
    'class Bus { #rows = load(); reset() { this.#rows = []; } run(es) { for (const e of es) { this.#rows.find((r) => r.id === e); this.#rows = next(e); } } }',
    'class Bus { #rows = load(); reset = () => { this.#rows = []; }; run(es) { for (const e of es) { this.#rows.find((r) => r.id === e); } } }',
    `${LOAD}queue.enqueue(function () { rows.find((r) => r.id === next); });`,
    `${LOAD}const best = rows.toSorted(byDate).at();`,
    'const ids = []; export default function () { if (!ids.includes(x)) ids.push(x); }',
    'function f() { const rows = load(); const first = rows.sort(byDate)[0]; use(rows); }',
    `${LOAD}const firsts = rows.filter((row, i) => i !== rows.findIndex((o) => o.id === row.id));`,
    `${LOAD}rows.toSorted(byDate)[0]++;`,
    `${LOAD}for (const e of events) { rows.find((r) => r.id === e.id); rows[0]++; }`,
    `${LOAD}for (const e of events) { rows.find((r) => r.id === e.id); ({ a: rows[0] } = e); }`,
    `${LOAD}for (const e of events) { rows.find((r) => r.id === e.id); } const box = { all: rows };`,
    `${LOAD}for (const e of events) { if (e !== rows.findIndex((r) => r.id === e.id)) rows.push(e); }`,
    'export function f(os: O[], rs: R[]) { for (let i = 0; i < 3; i += 1) { rs.filter((r) => r.id === os[i]!.id); } }',
    'export function f(os: O[], rs: R[]) { const seen = rs.map((r) => r.id); return os.filter((o, i) => seen.indexOf(o.id) === i); }',
    'export function f(os: O[], rs: R[]) { const seen = rs[pick]((r) => r.id); return os.filter((o) => seen.includes(o.id)); }',
  ],
  invalid: [
    {
      code: `${LOAD}const failed = []; collect(failed); failed.push(1); for (const i of failed) { use(rows.find((r) => r.id === i)); }`,
      errors: [MAP('rows', 'find', 'id')],
    },
    {
      code: 'class Bus { #rows = load(); reset() { this.#rows = []; } run(es) { for (const e of es) { this.#rows.find((r) => r.id === e); } } }',
      errors: [MAP('this.#rows', 'find', 'id')],
    },
    {
      code: 'const ids = []; for (const r of rows) { if (-1 === ids.indexOf(r)) ids.push(r); }',
      errors: [SET('ids', 'indexOf')],
    },
    {
      code: 'const ids = []; for (const r of rows) { if (!ids.some((id) => r.id === id)) ids.push(r.id); }',
      errors: [SET('ids', 'some')],
    },
    {
      code: 'let ids = []; for (const r of rows) { if (ids.includes(r)) continue; ids.push(r); } [ids] = fresh();',
      errors: [SET('ids', 'includes')],
    },
    {
      code: 'let ids = []; for (const r of rows) { if (!ids.includes(r)) ids.push(r); else ids = []; }',
      errors: [SET('ids', 'includes')],
    },
    {
      code: `${LOAD}for (const e of events) { rows.find((r) => r.id === \`k-\${e}\`); }`,
      errors: [MAP('rows', 'find', 'id')],
    },
    {
      code: 'class Bus { #rows; constructor() { this.#rows = load(); } run(es) { for (const e of es) { this.#rows.find((r) => r.id === e); } } }',
      errors: [MAP('this.#rows', 'find', 'id')],
    },
    {
      code: `${LOAD}for (let i = 0; i < events.length; i += 1) { rows.find((r) => r.id === events[i]); }`,
      errors: [MAP('rows', 'find', 'id')],
    },
    {
      code: 'export function f(os: O[], rs: R[]) { while (os.length > 0) { const o = os.pop()!; use(rs.filter((r) => r.id === o.id)); } }',
      errors: [GROUP('rs', 'id')],
    },
    {
      code: 'export function f(os: O[], rs: R[]) { for (let i = 0; i < os.length; i += 1) { use(rs.filter((r) => r.id === os[i]!.id)); } }',
      errors: [GROUP('rs', 'id')],
    },
    {
      code: 'export function f(os: O[], rs: R[]) { for (let i = 0; ; i += 1) { use(rs.filter((r) => r.id === os[i]!.id)); } }',
      errors: [GROUP('rs', 'id')],
    },
    {
      code: 'export function f(os: O[], rs: R[]) { for (let i = 0; i != 3; i += 1) { use(rs.filter((r) => r.id === os[i]!.id)); } }',
      errors: [GROUP('rs', 'id')],
    },
    {
      code: 'export function f(os: O[], rs: R[]) { for (let i = 0; i < "3"; i += 1) { use(rs.filter((r) => r.id === os[i]!.id)); } }',
      errors: [GROUP('rs', 'id')],
    },
    {
      code: 'export function f(os: O[], rs: R[]) { const seen = rs.map((r) => r.id); for (const i in os) { use(seen.includes(os[i]!.id)); } }',
      errors: [SCAN('seen', 'includes', 'os[i]!.id')],
    },
    {
      code: 'function f() { for (const e of events) { const rows = load(e); use(rows.sort(byDate)[0]); } }',
      errors: [SORT('sort')],
    },
  ],
});

const globals = typescriptRuleTester();

globals.run('no-costly-collection-form with declared globals', rule, {
  valid: [
    {
      code: 'const first = shared.sort(byDate)[0]; render(shared);',
      languageOptions: { globals: { shared: 'writable' } },
    },
  ],
  invalid: [],
});

tester.run('no-costly-collection-form: a method picked at run time', rule, {
  valid: ['const ids = []; for (const row of rows) { if (!ids[check](row)) ids.push(row); }'],
  invalid: [],
});
