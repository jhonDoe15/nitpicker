import type { RuleTests } from '../../eslint-plugin/test-support/engine-cases/answers/engine-case.mts';
import { typescriptRuleTester } from '../../eslint-plugin/test-support/rule-tester.mts';

const tester = typescriptRuleTester();

export function guard(title: string, validation: readonly string[], tests: RuleTests): void {
  tester.run(`no-handwritten-boundary-guard ${title}`, tests, {
    libraries: { validation, logger: [] },
  });
}

export const PREDICATE = 'function isUser(value: unknown): value is User { return true; }';
