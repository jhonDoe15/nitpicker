import { typescriptRuleTester } from '../../../../test-support/rule-tester.mts';
import { rule } from '../no-costly-collection-form.mts';

const tester = typescriptRuleTester();

tester.run('no-costly-collection-form: edge lookups', rule, {
  valid: [
    {
      name: 'a lodash matcher with a constant',
      code: `import find from 'lodash/find'; function f(rows: R[], users: U[]) { return rows.map((r) => find(users, { id: 'x' })); }`,
    },
    {
      name: 'a lodash matcher with two keys',
      code: `import find from 'lodash/find'; function f(rows: R[], users: U[]) { return rows.map((r) => find(users, { id: r.id, a: r.a })); }`,
    },
    {
      name: 'a lodash matcher with a computed key',
      code: `import find from 'lodash/find'; function f(rows: R[], users: U[]) { return rows.map((r) => find(users, { [r.k]: r.id })); }`,
    },
    {
      name: 'a lodash pair with three parts',
      code: `import find from 'lodash/find'; function f(rows: R[], users: U[]) { return rows.map((r) => find(users, ['id', r.id, r.a])); }`,
    },
    {
      name: 'a named function that compares a position',
      code: `function f(users: U[], rows: R[]) { function first(x: U, i: number) { return users.findIndex((u) => u.id === x.id) === i; } return rows.map(first); }`,
    },
    {
      name: 'a position in the walked list given as third parameter',
      code: `function f(rows: R[]) { return rows.filter((r, i, all) => all.findIndex((u) => u.id === r.id) === i); }`,
    },
    {
      name: 'a short list on both branches',
      code: `const B = [one]; function f(rows: R[], c: boolean) { const A = c ? B : B; return rows.map((r) => A.find((u) => u.id === r.id)); }`,
    },
    {
      name: 'lodash through an import assignment',
      code: `import _ = require('lodash'); function f(rows: R[], users: U[]) { return rows.map((r) => _.find(users, { id: r.id })); }`,
    },
    {
      name: 'a find on a nested object',
      code: `function f(rows: R[], users: U[]) { return rows.map((r) => a.b.find(users, { id: r.id })); }`,
    },
  ],
  invalid: [
    {
      name: 'a position with an array pattern item',
      code: `function f(rows: R[]) { return rows.filter(([a], i) => rows.findIndex((u) => u.id === a) === i); }`,
      errors: [{ messageId: 'lookupInLoop' }],
    },
    {
      name: 'a found item destructured to nothing',
      code: `function f(rows: R[], users: U[]) { return rows.map((r) => { const {} = users.find((u) => u.id === r.id); return r; }); }`,
      errors: [{ messageId: 'lookupInLoop' }],
    },
    {
      name: 'an array of unknown length',
      code: `function f(rows: R[], users: U[]) { const A = Array.from({ length: count }); return rows.map((r) => A.find((u) => u.id === r.id)); }`,
      errors: [{ messageId: 'lookupInLoop' }],
    },
    {
      name: 'a list made by a returned function',
      code: `function f(rows: R[]) { const A = make()(); return rows.map((r) => A.find((u) => u.id === r.id)); }`,
      errors: [{ messageId: 'lookupInLoop' }],
    },
    {
      name: 'lodash method imported as a namespace',
      code: `import * as find from 'lodash/find'; function f(rows: R[], users: U[]) { return rows.map((r) => find(users, { id: r.id })); }`,
      errors: [{ messageId: 'lookupInLoop' }],
    },
  ],
});
