import { configuredRuleTester, type TypedRuleTester } from '../../../test-support/rule-tester.mts';
import * as typescriptParser from '@typescript-eslint/parser';

export function createReactRuleTester(): TypedRuleTester {
  return configuredRuleTester({
    languageOptions: {
      ecmaVersion: 'latest',
      sourceType: 'module',
      parser: typescriptParser,
      parserOptions: { ecmaFeatures: { jsx: true } },
    },
  });
}

export const filename = '/repo/src/main/ui/panel.tsx';
