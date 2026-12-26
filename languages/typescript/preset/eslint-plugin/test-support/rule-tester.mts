import { RuleTester, type Linter } from 'eslint';
import * as typescriptParser from '@typescript-eslint/parser';
import { afterAll, afterEach, beforeAll, beforeEach, describe, it } from 'vitest';
import type { Fields } from '../../../../../shared/values/readers.mts';
import type { RuleTests } from './engine-cases/answers/engine-case.mts';
import { runOnEngine } from './engine-cases/run-on-engine.mts';

type RunCases = (title: string, tests: RuleTests, policy?: Fields) => void;

export type TypedRuleTester = {
  /** Checks what the engine reports for the rule that the title starts with. */
  readonly run: RunCases;
  /** The same for cases that say nothing about the changes the rule offers. */
  readonly runWithoutFixes: RunCases;
};

function typedRuleTester(tester: RuleTester, config: Linter.Config): TypedRuleTester {
  return {
    run(title, tests, policy = {}) {
      runOnEngine({ tester, title, config, tests, policy, offers: true });
    },
    runWithoutFixes(title, tests, policy = {}) {
      runOnEngine({ tester, title, config, tests, policy, offers: false });
    },
  };
}

export function configuredRuleTester(config: Linter.Config): TypedRuleTester {
  Object.assign(RuleTester, {
    afterAll,
    afterEach,
    beforeAll,
    beforeEach,
    describe,
    it,
    itOnly: it.only,
  });
  return typedRuleTester(new RuleTester(config), config);
}

export function typescriptRuleTester(parserOptions?: Linter.ParserOptions): TypedRuleTester {
  return configuredRuleTester({
    languageOptions: {
      ecmaVersion: 'latest',
      sourceType: 'module',
      parser: typescriptParser,
      ...(parserOptions === undefined ? {} : { parserOptions }),
    },
  });
}

export function cases(codes: readonly string[]): { code: string }[] {
  return codes.map((code) => ({ code }));
}

export function reported(
  messageId: string,
  codes: readonly string[],
): { code: string; errors: { messageId: string }[] }[] {
  return codes.map((code) => ({ code, errors: [{ messageId }] }));
}
