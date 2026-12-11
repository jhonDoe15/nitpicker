import tseslint from 'typescript-eslint';
import { configuredRuleTester } from '../../../test-support/rule-tester.mts';
import { rule as noSilentCatch } from '../no-silent-catch.mts';

const ruleTester = configuredRuleTester({
  languageOptions: { ecmaVersion: 'latest', sourceType: 'module', parser: tseslint.parser },
});

const filename = '/repo/src/main/feature.ts';

ruleTester.run('no-silent-catch', noSilentCatch, {
  valid: [
    'export default function () { try { execute(); } catch (error) { throw error; } }',
    'export default class { run() { try { execute(); } catch (error) { throw error; } } }',
    "try { execute(); } catch (error) { fail(new errors['HttpError']('failed', { cause: error })); }",
    "try { execute(); } catch (error) { return handlers['failure'](error); }",
    [
      'try { execute(); } catch ({ message, ...rest }) {',
      'const [, second = 1, ...others] = list; const { kind = 2 } = rest;',
      '[first, last] = pair; record(message, second, others, kind); }',
    ].join(' '),
  ].map((code) => ({ filename, code })),
  invalid: [
    {
      filename,
      code: 'try { execute(); } catch (error) { return; }',
      errors: [{ messageId: 'silent' }],
    },
    {
      filename,
      code: 'try { execute(); } catch (error) { [first, last] = pair; }',
      errors: [{ messageId: 'silent' }],
    },
  ],
});
