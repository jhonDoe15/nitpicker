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
