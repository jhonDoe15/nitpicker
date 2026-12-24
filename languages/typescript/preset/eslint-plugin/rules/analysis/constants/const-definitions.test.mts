import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from '../../config/no-undefined-only-env-check.mts';

const tester = typescriptRuleTester();
const filename = 'src/features/api/adapters/config.ts';

tester.run('no-undefined-only-env-check following only constants with one definition', rule, {
  valid: [
    { code: 'let url = process.env.URL; export const set = url !== undefined;', filename },
    { code: 'var url = process.env.URL; var url; export const set = url !== undefined;', filename },
    { code: 'export function set(url?: string) { return url !== undefined; }', filename },
    { code: 'export const set = unknownName !== undefined;', filename },
  ],
  invalid: [
    {
      code: 'const url = process.env.URL; export const set = url !== undefined;',
      filename,
      errors: [{ messageId: 'undefinedOnly' }],
    },
  ],
});
