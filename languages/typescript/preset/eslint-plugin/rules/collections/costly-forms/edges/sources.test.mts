import { typescriptRuleTester } from '../../../../test-support/rule-tester.mts';
import { rule } from '../no-costly-collection-form.mts';

const tester = typescriptRuleTester();

tester.run('no-costly-collection-form: edge sources', rule, {
  valid: [
    {
      name: 'a list handed to a constructor',
      code: `function f(rows: R[], s: S) { new W(s.users); return rows.map((r) => s.users.find((u) => u.id === r.id)); }`,
    },
    {
      name: 'a list handed to a computed Object method',
      code: `function f(rows: R[], s: S) { Object[k](s.users); return rows.map((r) => s.users.find((u) => u.id === r.id)); }`,
    },
    {
      name: 'a list put into an array that is handed on',
      code: `function f(rows: R[], s: S) { use([s.users]); return rows.map((r) => s.users.find((u) => u.id === r.id)); }`,
    },
    {
      name: 'a list put into an object that is handed on',
      code: `function f(rows: R[], s: S) { use({ list: s.users }); return rows.map((r) => s.users.find((u) => u.id === r.id)); }`,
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
      code: `function f(rows: R[], s: S) { const copy = s; use(copy.other); return rows.map((r) => s.users.find((u) => u.id === r.id)); }`,
    },
    {
      name: 'a shallow copy adds to the list',
      code: `function f(rows: R[], s: S) { const all = { ...s }; all.users.push(x); return rows.map((r) => s.users.find((u) => u.id === r.id)); }`,
    },
  ],
  invalid: [
    {
      name: 'a list named as a hook dependency',
      code: `function f(rows: R[], s: S) { useMemo(() => 1, [s.users]); return rows.map((r) => s.users.find((u) => u.id === r.id)); }`,
      errors: [{ messageId: 'lookupInLoop' }],
    },
    {
      name: 'a list used as a computed key',
      code: `function f(rows: R[], s: S) { const o = { [s.users]: 1 }; return rows.map((r) => s.users.find((u) => u.id === r.id)); }`,
      errors: [{ messageId: 'lookupInLoop' }],
    },
    {
      name: 'a list read deeply',
      code: `function f(rows: R[], s: S) { use(s.users[0].name.length); return rows.map((r) => s.users.find((u) => u.id === r.id)); }`,
      errors: [{ messageId: 'lookupInLoop' }],
    },
  ],
});
