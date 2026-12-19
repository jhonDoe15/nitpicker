import { cases, reported, typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from '../no-magic-numbers.mts';

const OPTIONS = [{ ignore: [0, 1] }];
const MAGIC = 'noMagic';

function inFunction(statement: string): string {
  return `function handler(res, x) { ${statement} }`;
}

function withOptions(codes: readonly string[]): { code: string; options: typeof OPTIONS }[] {
  return cases(codes).map((entry) => ({ ...entry, options: OPTIONS }));
}

function invalid(codes: readonly string[]): ReturnType<typeof reported> {
  return reported(MAGIC, codes).map((entry) => ({ ...entry, options: OPTIONS }));
}

typescriptRuleTester().run('nitpicker/no-magic-numbers', rule, {
  valid: withOptions([
    'const SECONDS = 24 * 60 * 60;',
    'export const SECONDS = 24 * 60 * 60;',
    inFunction('res.status(404);'),
    inFunction('reply.code(404);'),
    inFunction('res.json({}, 404);'),
    inFunction('res.redirect(301, x);'),
    inFunction('res.redirect(x, 301);'),
    inFunction('fail(404);'),
    inFunction('throw new ValidationError(1, 422);'),
    inFunction('return res.status === 404;'),
    inFunction('return 404 === res.status;'),
    inFunction('return res?.statusCode !== 500;'),
    inFunction('res.status = 404;'),
    inFunction('return x.toFixed(3);'),
    inFunction('return x.toPrecision(5);'),
  ]),
  invalid: invalid([
    'let total = 1 * 60;',
    inFunction('const total = 1 * 60; return total;'),
    'if (true) { const total = 1 * 60; }',
    'declare module "shapes" { export const total = 1 * 60; }',
    'run(1 * 60);',
    inFunction('return 1 * 60;'),
    inFunction('return () => 1 * 60;'),
    inFunction('return -5;'),
    inFunction('return 7n;'),
    inFunction('return 150.5;'),
    inFunction('res.status(99);'),
    inFunction('res.status(600);'),
    inFunction('res.status(1, 404);'),
    inFunction('res.fail(404);'),
    inFunction('foo(404);'),
    inFunction('(0, run)(404);'),
    inFunction('run(1, 404);'),
    inFunction('return [404];'),
    inFunction('return x < 404;'),
    inFunction('return x === 404;'),
    inFunction('return res.size === 404;'),
    inFunction('return res[status] === 404;'),
    inFunction('x = 404;'),
    inFunction('return run(3);'),
    inFunction('return x.toString(3);'),
    inFunction('return 3 + x;'),
  ]),
});

typescriptRuleTester().run('nitpicker/no-magic-numbers with enforced constants', rule, {
  valid: [],
  invalid: [
    {
      code: 'function handler() { let total = 5; return total; }',
      options: [{ enforceConst: true }],
      errors: [{ messageId: 'useConst' }],
    },
  ],
});
