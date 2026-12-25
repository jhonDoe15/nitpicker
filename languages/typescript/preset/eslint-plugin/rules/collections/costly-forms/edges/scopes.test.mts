import { typescriptRuleTester } from '../../../../test-support/rule-tester.mts';
import { rule } from '../no-costly-collection-form.mts';

const tester = typescriptRuleTester();

tester.run('no-costly-collection-form: edge scopes', rule, {
  valid: [
    {
      name: 'a private list and a computed call on a parameter',
      code: `class A { private list: U[] = []; fill(u: U) { this.list = [u]; } f(rows: R[], cb: C) { return rows.map((r) => { cb[m](r); return this.list.find((u) => u.id === r.id); }); } }`,
    },
    {
      name: 'a private list searched by a local function',
      code: `class A { private list: U[] = []; fill(u: U) { this.list = [u]; } f(rows: R[]) { const g = (r: R) => this.list.find((u) => u.id === r.id); return rows.map(g); } }`,
    },
    {
      name: 'a quoted key in a pattern',
      code: `function f(rows: R[], users: U[]) { return rows.map((r) => users.find(({ 'id': id }) => id === r.id)); }`,
    },
    {
      name: 'a pattern with a default',
      code: `function f(rows: R[], users: U[]) { return rows.map((r) => users.find(({ id = 1 }) => id === r.id)); }`,
    },
    {
      name: 'a search in a case that returns',
      code: `function f(rows: R[], users: U[]) { for (const r of rows) { switch (r.k) { case 1: use(users.find((u) => u.id === r.id)); return; } } }`,
    },
    {
      name: 'a list on an object with includes',
      code: `function f(rows: R[], s: S) { const ids = s.a.map((o) => o.id); return rows.filter((r) => s.ids.includes(r.id)); }`,
    },
    {
      name: 'a list made by a call of another function',
      code: `function f(rows: R[]) { return rows.filter((r) => make(all).includes(r.id)); }`,
    },
    {
      name: 'a value from outside the loop',
      code: `function f(rows: R[], b: T[]) { const ids = b.map((x) => x.id); for (const r of rows) { use(ids.includes(GLOBAL)); } }`,
    },
    {
      name: 'an inner loop that returns the other items',
      code: `function f(rows: R[], users: U[]) { for (const r of rows) { for (const u of users) { if (u.id !== r.id) return u; use(u); } } }`,
    },
    {
      name: 'a sorted list read at an unknown position',
      code: `function f(rows: R[], users: U[]) { return rows.map((r) => users.sort((a, b) => a.n - b.n)[k]); }`,
    },
    {
      name: 'sorts whose end is not taken',
      code: `function f(xs: X[]) { const a = xs.sort(cmp)[0]; const b = xs.toSorted(cmp).at(k); const c = xs.toSorted(cmp).pop(1); const [d, e] = xs.toSorted(cmp); xs.toSorted(cmp).map(g); }`,
    },
  ],
  invalid: [
    {
      name: 'a private list and a call on another object',
      code: `class A { private list: U[] = []; fill(u: U) { this.list = [u]; } f(rows: R[]) { return rows.map((r) => { this.other.thing(); return this.list.find((u) => u.id === r.id); }); } }`,
      errors: [{ messageId: 'lookupInLoop' }],
    },
    {
      name: 'a nested pattern',
      code: `function f(rows: R[], users: U[]) { return rows.map((r) => users.find(({ a: { id } }) => id === r.id)); }`,
      errors: [{ messageId: 'lookupInLoop' }],
    },
    {
      name: 'a search before a return that a continue can skip',
      code: `function f(rows: R[], users: U[]) { for (const r of rows) { if (r.ok) { if (r.skip) continue; use(users.find((u) => u.id === r.id)); return; } } }`,
      errors: [{ messageId: 'lookupInLoop' }],
    },
    {
      name: 'a counter that steps by one',
      code: `function f(rows: R[], b: T[]) { const ids = b.map((x) => x.id); let n = 0; while (n < rows.length) { use(ids.includes(rows[n].id)); n += 1; } }`,
      errors: [{ messageId: 'scanInLoop' }],
    },
    {
      name: 'a destructured constant of the file',
      code: `const [KEY] = list; function f(rows: R[], users: U[]) { for (const r of rows) { for (const u of users) { if (u.kind === KEY) use(u, r); } } }`,
      errors: [{ messageId: 'nestedLookup' }],
    },
    {
      name: 'a counted inner loop',
      code: `function f(rows: R[], users: U[]) { for (const r of rows) { for (let i = 0; i < users.length; i++) { if (users[i].id === r.id) use(users[i]); } } }`,
      errors: [{ messageId: 'nestedLookup' }],
    },
  ],
});
