import { typescriptRuleTester } from '../../../../test-support/rule-tester.mts';
import { rule } from '../no-costly-collection-form.mts';

const tester = typescriptRuleTester();

const rows = (name: string, body: string) => ({
  name,
  code: `function f(rows: R[], users: U[]) { ${body} }`,
});

const loaded = (name: string, body: string) => ({
  name,
  code: `function f(rows: R[], m: M) { const users = load(); ${body} }`,
});

const found = <T extends object>(testCase: T) => ({
  ...testCase,
  errors: [{ messageId: 'lookupInLoop' as const }],
});

tester.run('no-costly-collection-form: edge shapes', rule, {
  valid: [
    rows('another object compared', 'return rows.map((r) => users.find(() => o.x === r.id));'),
    {
      name: 'a lodash shorthand with a computed key',
      code: `import { find } from 'lodash'; function f(rows: R[], users: U[]) { return rows.map((r) => find(users, { [r.k]: r.id })); }`,
    },
    {
      name: 'a lodash shorthand with a quoted key',
      code: `import { find } from 'lodash'; function f(rows: R[], users: U[]) { return rows.map((r) => find(users, { 'a b': r.id })); }`,
    },
    {
      name: 'a lodash method imported by a quoted name',
      code: `import { 'find' as search } from 'lodash'; function f(rows: R[], users: U[]) { return rows.map((r) => search(users, { id: r.id })); }`,
    },
    rows(
      'an inner loop that returns a value',
      'for (const r of rows) { for (const u of users) { if (u.id !== r.id) return 1; use(u); } }',
    ),
    rows(
      'a while loop inside a loop',
      'for (const r of rows) { while (go()) { if (users[0].id === r.id) use(r); } }',
    ),
    rows(
      'a list on a computed member',
      'return rows.map((r) => s[r.k].users.find((u) => u.id === r.id));',
    ),
    rows(
      'a key written through a method',
      'for (const r of rows) { use(users.find((u) => u.id() === r.id())); r.seen = true; }',
    ),
    rows(
      'a list mapped differently on each pass',
      'return rows.filter((r) => users.map((u) => u.a + r.b).includes(r.id));',
    ),
    loaded(
      'values taken with an argument',
      'return rows.map((r) => [...m.values(1)].find((u) => u.id === r.id));',
    ),
    loaded(
      'a spread that is not of values',
      'return rows.map((r) => [...m].find((u) => u.id === r.id));',
    ),
    loaded(
      'a copy of the list handed on',
      'use({ ...users }); return rows.map((r) => users.find((u) => u.id === r.id));',
    ),
    {
      name: 'a position searched in a private list across a wait',
      code: `class A { private readonly list: string[] = load(); async f(rows: R[]) { for (const r of rows) { await go(); use(this.list.indexOf(r.id)); } } }`,
    },
    {
      name: 'a search in an element handler',
      filename: 'edge.tsx',
      code: `function f(users: U[], ids: string[]) { return <A onPick={(id: string) => users.find((u) => u.id === ids[0])} />; }`,
    },
    {
      name: 'a list collected inside an element handler',
      filename: 'edge.tsx',
      code: `function f() { const seen: U[] = []; return <A onPick={(id: string) => { seen.push({ id }); use(seen.find((u) => u.id === id)); }} />; }`,
    },
    rows(
      'a duplicate check inside a local function',
      'const seen: R[] = []; const add = (r: R) => { if (!seen.some((u) => u.id === r.id)) seen.push(r); }; for (const r of rows) add(r); return seen;',
    ),
  ],
  invalid: [
    found(
      loaded(
        'a list taken apart',
        'const [first] = users; return rows.map((r) => users.find((u) => u.id === r.id));',
      ),
    ),
    found(
      loaded(
        'a list spread into a new one',
        'const copy = [...users]; return rows.map((r) => users.find((u) => u.id === r.id));',
      ),
    ),
    found(
      loaded(
        'the values of a map',
        'return rows.map((r) => [...m.values()].find((u) => u.id === r.id));',
      ),
    ),
    found(
      rows(
        'a loop that counts down',
        'for (let i = rows.length; i > 0; i--) { use(users.find((u) => u.id === i)); }',
      ),
    ),
    found(
      rows(
        'a key written by a helper',
        'function reset(x: R) { x.id = 1; } for (const r of rows) { use(users.find((u) => u.id === r.id)); reset(r); }',
      ),
    ),
    {
      name: 'a collected list searched in a callback',
      code: `function f(rows: R[]) { const seen: U[] = []; return rows.map((r) => seen.find((u) => u.id === r.id)); }`,
      errors: [{ messageId: 'lookupInLoop' }],
    },
  ],
});

tester.run('no-costly-collection-form: more edge shapes', rule, {
  valid: [
    {
      name: 'a value on this compared',
      code: 'function f(rows: R[], users: U[]) { return rows.map((r) => users.find(({ id }) => this.thing === r.id)); }',
    },
    {
      name: 'a collected list searched in a function passed on',
      code: 'function f(rows: R[]) { const seen: U[] = []; const g = (r: R) => seen.find((u) => u.id === r.id); return rows.map(g); }',
    },
    {
      name: 'a collected list filtered for first positions',
      code: 'function f(rows: R[]) { const seen: R[] = []; for (const r of rows) seen.push(r); return seen.filter((x, i) => seen.findIndex((y) => y.id === x.id) === i); }',
    },
    {
      name: 'values of a plain call',
      code: 'function f(rows: R[]) { return rows.map((r) => [...values()].find((u) => u.id === r.id)); }',
    },
    {
      name: 'a key behind a computed member',
      code: 'function f(rows: R[], users: U[]) { return rows.map((r) => users.find((u) => u[k].id === r.id)); }',
    },
    {
      name: 'a value counted down outside the loop',
      code: 'function f(users: U[]) { let i = 10; while (go()) { i--; use(users.filter((u) => u.id === i)); } }',
    },
    {
      name: 'a key that is a method call',
      code: 'function f(rows: R[], users: U[]) { for (const r of rows) { use(users.find((u) => u.toString() === r.id)); r.seen = true; } }',
    },
    {
      name: 'a search in a function passed on',
      code: 'function f(rows: R[], users: U[]) { const g = (r: R) => users.find((u) => u.id === r.id); return rows.map(g); }',
    },
  ],
  invalid: [
    {
      name: 'a duplicate check by a local predicate',
      code: 'function f(rows: R[]) { for (const r of rows) { const pick = (u: R, i: number) => rows.findIndex((y) => y.id === u.id) !== i; use(rows.filter(pick)); } }',
      errors: [{ messageId: 'lookupInLoop' }],
    },
    {
      name: 'a list beside an object taken apart',
      code: 'function f(rows: R[], s: S) { const [a] = s; return rows.map((r) => s.users.find((u) => u.id === r.id)); }',
      errors: [{ messageId: 'lookupInLoop' }],
    },
    {
      name: 'a lodash method imported as a namespace',
      code: "import * as search from 'lodash/find'; function f(rows: R[], users: U[]) { return rows.map((r) => search(users, { id: r.id })); }",
      errors: [{ messageId: 'lookupInLoop' }],
    },
    {
      name: 'a list read by a lodash function',
      code: "import { map } from 'lodash'; function f(rows: R[]) { const users = load(); map(users, (u) => u.id); return rows.map((r) => users.find((u) => u.id === r.id)); }",
      errors: [{ messageId: 'lookupInLoop' }],
    },
    {
      name: 'a key written by a local arrow',
      code: 'function f(rows: R[], users: U[]) { for (const r of rows) { use(users.find((u) => u.id === r.id)); const h = (x: R) => { x.id = 1; }; h(r); } }',
      errors: [{ messageId: 'lookupInLoop' }],
    },
    {
      name: 'a private list searched across a wait',
      code: 'class A { private readonly list: U[] = load(); async f(rows: R[]) { for (const r of rows) { await go(); use(this.list.findIndex((u) => u.id === r.id)); } } }',
      errors: [{ messageId: 'lookupInLoop' }],
    },
    {
      name: 'an inner walk that returns early',
      code: 'function f(rows: R[], users: U[]) { rows.forEach((r) => { users.forEach((u) => { if (u.id !== r.id) return; use(u); }); }); }',
      errors: [{ messageId: 'nestedLookup' }],
    },
  ],
});

tester.run('no-costly-collection-form: lodash behind a namespace or an alias', rule, {
  valid: [],
  invalid: [
    {
      name: 'a lookup through a namespace import',
      code: `import * as _ from 'lodash'; function f(rows: R[], users: U[]) { return rows.map((r) => _.find(users, { id: r.id })); }`,
      errors: [{ messageId: 'lookupInLoop' }],
    },
    {
      name: 'a list taken out of an object and read by lodash',
      code: `import { map } from 'lodash'; function f(rows: R[], s: S) { const { users } = s; map(users, (u) => u.id); return rows.map((r) => s.users.find((u) => u.id === r.id)); }`,
      errors: [{ messageId: 'lookupInLoop' }],
    },
  ],
});

tester.run('no-costly-collection-form: positions and spread constants', rule, {
  valid: [],
  invalid: [
    {
      name: 'a position compared with a number that is not the second parameter',
      code: `function f(rows: R[], users: U[]) { const at = 3; return rows.map((r) => users.findIndex((u) => u.id === r.id) !== at); }`,
      errors: [{ messageId: 'lookupInLoop' }],
    },
    {
      name: 'the values of an object that spreads another',
      code: `const ALL = { ...base, a: { id: 1 } }; function f(rows: R[]) { return rows.map((r) => Object.values(ALL).find((s) => s.id === r.id)); }`,
      errors: [{ messageId: 'lookupInLoop' }],
    },
  ],
});
