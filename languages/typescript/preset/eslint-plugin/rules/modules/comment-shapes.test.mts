import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-comments.mts';

const tester = typescriptRuleTester();

const member = (key: string) => `export type Config = {\n  /** The a b. */\n  ${key}: string;\n};`;
const internal = [{ messageId: 'internalDocComment' }];
const jsdocTypes = [{ jsdocTypes: true }];

tester.run('no-comments for doc comment positions', rule, {
  valid: [{ code: member('1') }, { code: member('[keys.a]') }],
  invalid: [
    {
      code: member("'a-b'"),
      output: "export type Config = {\n  'a-b': string;\n};",
      errors: [{ messageId: 'restatingDocComment', data: { name: 'a-b' } }],
    },
    {
      code: 'export const pair = [1, /** Second. */ , 2];',
      output: 'export const pair = [1, , 2];',
      errors: internal,
    },
    {
      code: '/** The a b. */\nexport const aB = 1;',
      output: 'export const aB = 1;',
      errors: [{ messageId: 'restatingDocComment', data: { name: 'aB' } }],
    },
  ],
});

tester.run('no-comments for JSDoc casts', rule, {
  valid: [
    { options: jsdocTypes, code: '/** @type {Foo} */\nconst a = value;' },
    { options: jsdocTypes, code: 'const a = /** @type {const} */ (value);' },
  ],
  invalid: [
    {
      options: jsdocTypes,
      code: 'const a = /** @type {Foo} */ (value);',
      errors: [{ messageId: 'jsdocCast' }],
    },
  ],
});
