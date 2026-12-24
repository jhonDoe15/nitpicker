import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-misplaced-middleware.mts';

const fixtures = path.resolve(
  import.meta.dirname,
  '../../../../../../engine/tests/fixtures/middlewareorder',
);

function fixture(file: string): { code: string; filename: string } {
  const filename = path.join(fixtures, file);
  return { code: readFileSync(filename, 'utf8'), filename };
}

function reported(file: string, found: readonly (readonly [number, string])[]) {
  return { ...fixture(file), errors: found.map(([line, messageId]) => ({ line, messageId })) };
}

typescriptRuleTester().run('no-misplaced-middleware reports what the engine rule reports', rule, {
  valid: readdirSync(fixtures)
    .filter((file) => file === 'fine.js' || file.startsWith('kept-'))
    .map((file) => fixture(file)),
  invalid: [
    reported('late.ts', [[8, 'lateParser']]),
    reported('handlers.js', [
      [4, 'earlyHandler'],
      [5, 'threeParameters'],
      [7, 'lateParser'],
    ]),
  ],
});
