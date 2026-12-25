import { typescriptRuleTester } from '../../../../test-support/rule-tester.mts';
import { rule } from '../no-costly-collection-form.mts';

const tester = typescriptRuleTester();

tester.run('no-costly-collection-form: edge changes', rule, {
  valid: [
    {
      name: 'a lodash walk writes the key',
      code: `function f(rows: R[], users: U[]) { for (const r of rows) { use(users.find((u) => u.id === r.id)); _.forEach(users, (v) => { v.id = next(v); }); } }`,
    },
    {
      name: 'the found item is written directly',
      code: `function f(rows: R[], users: U[]) { for (const r of rows) { users.find((u) => u.id === r.id)!.id = r.next; } }`,
    },
    {
      name: 'an item by position is written',
      code: `function f(rows: R[], users: U[]) { for (const r of rows) { use(users.find((u) => u.id === r.id)); users[0].id = r.next; } }`,
    },
    {
      name: 'a polling loop with a key from outside',
      code: `async function f(s: S, target: T) { while (!s.done) { await sleep(1); use(s.list.find((x) => x.id === target.id)); } }`,
    },
    {
      name: 'a recursive search',
      code: `const users: U[] = load(); function visit(n: N) { use(users.find((u) => u.id === n.id)); n.kids.forEach(visit); }`,
    },
    {
      name: 'a computed owner',
      code: `function f(rows: R[], s: S) { return rows.map((r) => s[k].users.find((u) => u.id === r.id)); }`,
    },
  ],
  invalid: [
    {
      name: 'a function declared nearby writes its parameter',
      code: `function f(rows: R[], users: U[]) { function bump(v: U) { v.id = 1; } for (const r of rows) { use(users.find((u) => u.id === r.id), bump); } }`,
      errors: [{ messageId: 'lookupInLoop' }],
    },
    {
      name: 'a callback of another function writes the key',
      code: `function f(rows: R[], users: U[]) { for (const r of rows) { use(users.find((u) => u.id === r.id)); run((v) => { v.id = 1; }); } }`,
      errors: [{ messageId: 'lookupInLoop' }],
    },
    {
      name: 'another list by position is written',
      code: `function f(rows: R[], users: U[]) { for (const r of rows) { use(users.find((u) => u.id === r.id)); r.list[0].id = 1; other[k].id = 2; } }`,
      errors: [{ messageId: 'lookupInLoop' }],
    },
    {
      name: 'the key comes from a computed call',
      code: `function f(rows: R[], users: U[], q: Q) { for (const r of rows) { use(users.find((u) => u.id === q[k]())); } }`,
      errors: [{ messageId: 'lookupInLoop' }],
    },
    {
      name: 'a cursor moves while the loop waits',
      code: `async function f(s: S) { let cur = first(); while (cur) { await sleep(1); use(s.list.find((x) => x.id === cur.id)); cur = after(cur); } }`,
      errors: [{ messageId: 'lookupInLoop' }],
    },
    {
      name: 'a render prop child',
      code: `function f(rows: R[], users: U[]) { return rows.map((r) => <Row>{() => users.find((u) => u.id === r.id)}</Row>); }`,
      filename: 'edge.tsx',
      errors: [{ messageId: 'lookupInLoop' }],
    },
    {
      name: 'a namespaced attribute',
      code: `function f(rows: R[], users: U[]) { return rows.map((r) => <Row on:Click={() => users.find((u) => u.id === r.id)} />); }`,
      filename: 'edge.tsx',
      errors: [{ messageId: 'lookupInLoop' }],
    },
  ],
});
