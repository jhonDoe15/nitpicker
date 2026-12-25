import { typescriptRuleTester } from '../../../../test-support/rule-tester.mts';
import { rule } from '../no-costly-collection-form.mts';

const tester = typescriptRuleTester();

tester.run('no-costly-collection-form: edge collected', rule, {
  valid: [
    {
      name: 'an imported list',
      code: `import { out } from './x'; function f(rows: R[]) { for (const r of rows) { const e = out.find((x) => x.id === r.id); if (!e) out.push({ id: r.id }); } }`,
    },
    {
      name: 'a list handed in',
      code: `function f(rows: R[], out: X[]) { for (const r of rows) { const e = out.find((x) => x.id === r.id); if (!e) out.push({ id: r.id }); } }`,
    },
    {
      name: 'the collected item is the callback parameter',
      code: `function f(rows: R[]) { const out: X[] = []; rows.forEach((r) => { const e = out.find((x) => x.id === r.id); if (!e) out.push(r); }); }`,
    },
    {
      name: 'the collected item is made by a call',
      code: `function f(rows: R[]) { const out: X[] = []; for (const r of rows) { const e = out.find((x) => x.id === r.id); if (!e) out.push(make(r)); } }`,
    },
    {
      name: 'a nested spread of unknown keys',
      code: `function f(rows: R[]) { const out: X[] = []; for (const r of rows) { const e = out.find((x) => x.id === r.id); if (!e) out.push({ id: r.id, ...{ ...r.extra } }); } }`,
    },
    {
      name: 'an item is deleted',
      code: `function f(rows: R[]) { const out: X[] = []; for (const r of rows) { const e = out.find((x) => x.id === r.id); if (!e) out.push({ id: r.id }); delete out[0]; } }`,
    },
    {
      name: 'a computed method of the collected list',
      code: `function f(rows: R[]) { const out: X[] = []; for (const r of rows) { const e = out.find((x) => x.id === r.id); if (!e) out.push({ id: r.id }); out[m](r); } }`,
    },
    {
      name: 'an item is replaced by another value',
      code: `function f(rows: R[]) { const out: X[] = []; for (const r of rows) { const e = out.find((x) => x.id === r.id); if (!e) out.push({ id: r.id }); out[0] = r.other; } }`,
    },
    {
      name: 'a recursive visitor without a loop',
      code: `const out: X[] = []; function visit(n: N) { const e = out.find((x) => x.id === n.id); if (!e) out.push({ id: n.id }); n.kids.forEach(visit); }`,
    },
    {
      name: 'a computed reduce call',
      code: `function f(rows: R[]) { const out = xs[m]((acc, r) => { if (!acc.find((x) => x.id === r.id)) acc.push({ id: r.id }); return acc; }, []); }`,
    },
  ],
  invalid: [
    {
      name: 'a conditional spread after the key',
      code: `function f(rows: R[]) { const out: X[] = []; for (const r of rows) { const e = out.find((x) => x.id === r.id); if (!e) out.push({ id: r.id, ...(r.at && { at: r.at }) }); } }`,
      errors: [{ messageId: 'listAsMap' }],
    },
    {
      name: 'items are only read',
      code: `function f(rows: R[]) { const out: X[] = []; for (const r of rows) { const e = out.find((x) => x.id === r.id); if (!e) out.push({ id: r.id }); use(out[0].n, out.length); } }`,
      errors: [{ messageId: 'listAsMap' }],
    },
    {
      name: 'a loop at the top of the module',
      code: `const out: X[] = []; for (const r of rows) { const e = out.find((x) => x.id === r.id); if (!e) out.push({ id: r.id }); }`,
      errors: [{ messageId: 'listAsMap' }],
    },
  ],
});
