import { cases, typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from '../require-atomic-updates.mts';

const VALUE = 'nonAtomicUpdate';
const OBJECT = 'nonAtomicObjectUpdate';

function inFunction(body: string): string {
  return `let cfg = {}; let total = 0; async function f(x) { ${body} }`;
}

function bodies(statements: readonly string[]): { code: string }[] {
  return cases(statements.map(inFunction));
}

function reports(messageId: string, statements: readonly string[]) {
  return statements.map((statement) => ({
    code: inFunction(statement),
    errors: [{ messageId }],
  }));
}

typescriptRuleTester().run('nitpicker/require-atomic-updates', rule, {
  valid: bodies([
    'total = (await x) + total;',
    'cfg.a = cfg.b + await x;',
    'cfg[0] = cfg[1] + await x;',
    '[cfg.a] = [await x];',
    'const saved = total; await x; total = saved;',
    'const saved = total; await x; total = saved!;',
    'let saved = total; saved = total; await x; total = saved;',
    'let saved; saved = total; await x; total = saved;',
    'const saved = cfg.a; await x; cfg.a = foo();',
    'await x; cfg.a = missing;',
  ]),
  invalid: [
    ...reports(VALUE, [
      'total = total + await x;',
      'total += await x;',
      'const [first] = total; await x; total = first;',
      'let saved = total; saved += 1; await x; total = saved;',
      'let saved = total; saved = foo(); await x; total = saved;',
      'let saved = 1; ({ saved } = total); await x; total = saved;',
      'const saved = total; for (total of await x) {}',
    ]),
    ...reports(OBJECT, [
      'cfg.a = cfg.a + await x;',
      'cfg.a = cfg?.a! + await x;',
      'cfg.a = (cfg as any).a + await x;',
      'cfg[x] = cfg[x] + await x;',
      "cfg['a'] = cfg.a + await x;",
      'const saved = cfg.a; await x; cfg.a = saved + 1;',
      'const saved = cfg.a; cfg[await x] = saved;',
      '[total] = [total + await x];',
      'const copy = cfg; cfg.a = copy.a + await x;',
      'const { a } = cfg; cfg.a = a + await x;',
      'const { a: { b } } = cfg; cfg.a = b + await x;',
      'const { [x]: b } = cfg; cfg.a = b + await x;',
      'const [b] = cfg; cfg.a = b + await x;',
      'const { a = 1 } = cfg; cfg.a = a + await x;',
      'const { ...r } = cfg; cfg.a = r.a + await x;',
      'const k = x; cfg[k] = cfg[k] + await x;',
      "const { 'a': r } = cfg; cfg.a = r + await x;",
      'const { [x + 1]: r } = cfg; cfg.a = r + await x;',
      'const r = cfg; cfg.a = r.a.b.c.d.e.f.g.h.i.j.k.l.m.n.o.p.q.r + await x;',
      'const { [1]: one, 2: r } = cfg; cfg.a = r + await x; cfg[2] = r + await x;',
      'const r = cfg; cfg.a = r.a.b.c.d.e.f.g.h.i.j.k.l + await x;',
      'const k = { a: 1 }; cfg.a = { a: cfg.a }.a + await x;',
    ]),
  ],
});
