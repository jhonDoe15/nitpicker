import { RuleTester, type Linter, type Rule } from 'eslint';
import * as typescriptParser from '@typescript-eslint/parser';
import { afterAll, afterEach, beforeAll, beforeEach, describe, it } from 'vitest';
import type { Fields } from '../../../../../shared/values/readers.mts';
import type { RuleTests } from './engine-cases/answers/engine-case.mts';
import { runOnEngine } from './engine-cases/run-on-engine.mts';

export type TypedRuleTester = {
  run(name: string, rule: unknown, tests: RuleTests, policy?: Fields): void;
  runWithoutEngine(name: string, rule: unknown, tests: RuleTests): void;
};

function isRuleModule(value: unknown): value is Rule.RuleModule {
  return (
    typeof value === 'object' &&
    value !== null &&
    'create' in value &&
    typeof value.create === 'function'
  );
}

export function ruleModule(value: unknown): Rule.RuleModule {
  if (!isRuleModule(value)) {
    throw new TypeError('The value is not an ESLint rule module.');
  }
  return value;
}

function typedRuleTester(tester: RuleTester, config: Linter.Config): TypedRuleTester {
  return {
    run(name, rule, tests, policy = {}) {
      const checked = ruleModule(rule);
      tester.run(name, checked, tests);
      runOnEngine({ tester, title: name, rule: checked, config, tests, policy });
    },
    runWithoutEngine(name, rule, tests) {
      tester.run(name, ruleModule(rule), tests);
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
