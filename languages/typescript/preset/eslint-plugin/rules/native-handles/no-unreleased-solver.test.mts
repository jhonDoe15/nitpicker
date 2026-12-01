import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-unreleased-solver.mts';

const tester = typescriptRuleTester();

function invalid(code: string) {
  return { code, errors: [{ messageId: 'unreleasedSolver' }] };
}

tester.run('no-unreleased-solver', rule, {
  valid: [
    // released in a finally
    'async function sat(z3, a) { const solver = new z3.Solver(); try { solver.add(...a); return await solver.check(); } finally { solver.release(); } } export const f = async (qs) => { for (const q of qs) await sat(z3, q); };',
    // released before the only return
    'async function sat(z3, a) { const solver = new z3.Solver(); solver.add(...a); const r = await solver.check(); solver.release(); return r; } export const f = async (qs) => { for (const q of qs) await sat(z3, q); };',
    // released at the end of a function without return
    'export async function f(z3, qs) { for (const q of qs) { const solver = new z3.Solver(); solver.add(q); await solver.check(); solver.delete(); } }',
    // not repeated: created once per run
    'export async function once(z3, a) { const solver = new z3.Solver(); solver.add(...a); return solver.check(); }',
    // escapes: returned, stored, passed on
    'export function f(z3, qs) { for (const q of qs) { const solver = new z3.Solver(); keep(solver); } }',
    'export function f(z3, qs) { const out = []; for (const q of qs) { const solver = new z3.Solver(); out.push(solver); } return out; }',
    'export function make(z3, qs) { return qs.map((q) => { const solver = new z3.Solver(); return solver; }); }',
    // a solver kept in a field
    'class Pool { fill(z3, qs) { for (const q of qs) { this.solver = new z3.Solver(); } } }',
    // other classes
    'export function f(z3, qs) { for (const q of qs) { const c = new z3.Context(); c.check(); } }',
    'export function f(qs) { for (const q of qs) { const s = new Solver(); s.check(); } }',
    'export function f(z3, qs) { for (const q of qs) { const s = new z3[q.kind](); s.check(); } }',
    'export function f(z3, qs) { for (const q of qs) { const solver = new z3.Solver(); solver[q.method](q); solver.release(); } }',
    "export function f(z3, qs) { for (const q of qs) { switch (q.kind) { case 'sat': const solver = new z3.Solver(); solver.check(); solver.release(); break; } } }",
    'once(async (q) => { const solver = new z3.Solver(); solver.check(); });',
    '(async () => { const solver = new z3.Solver(); solver.check(); })();',
    "worker['onmessage'] = async (q) => { const solver = new z3.Solver(); solver.check(); };",
  ],
  invalid: [
    invalid(
      'async function sat(z3, a) { const solver = new z3.Solver(); solver.add(...a); return solver.check(); } export const f = async (qs) => { for (const q of qs) await sat(z3, q); };',
    ),
    invalid(
      'export async function f(z3, qs) { for (const q of qs) { const solver = new z3.Solver(); solver.add(q); await solver.check(); } }',
    ),
    invalid(
      "parentPort.on('message', async (q) => { const solver = new z3.Optimize(); solver.add(q); parentPort.postMessage(await solver.check()); });",
    ),
    invalid(
      'export const f = (qs) => Promise.all(qs.map(async (q) => { const fp = new z3.Fixedpoint(); return fp.query(q); }));',
    ),
    invalid(
      'worker.onmessage = async (q) => { const solver = new z3.Solver(); solver.add(q); await solver.check(); };',
    ),
    invalid(
      'export function f(z3, qs) { for (const q of qs) { for (let solver = new z3.Solver(); q.more; ) { solver.add(q); solver.release(); } } }',
    ),
    // released on one path only
    invalid(
      'export async function f(z3, qs) { for (const q of qs) { const solver = new z3.Solver(); if (q.skip) { return null; } solver.add(q); await solver.check(); solver.release(); } }',
    ),
    // release is not in a finally and an early return skips it
    invalid(
      'async function sat(z3, a) { const solver = new z3.Solver(); if (a.length === 0) { return true; } const r = await solver.check(); solver.release(); return r; } export const f = async (qs) => { for (const q of qs) await sat(z3, q); };',
    ),
  ],
});
