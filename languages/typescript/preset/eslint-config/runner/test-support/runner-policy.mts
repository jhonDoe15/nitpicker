import type { Linter } from 'eslint';
import { policyPart } from '../../../test-support/policy-part.mts';

/** The rules of a runner's own plugin, and the one against the test functions of another runner. */
export const RUNNER_RULES = /^(?:(?:vitest|jest|mocha|node-test)\/|no-restricted-imports$)/u;

/** What the lint policy sets for the test files of a project with this runner, with only the rules that match. */
export async function runnerPolicy(runner: string, wanted: RegExp): Promise<Linter.Config> {
  const project = { policy: { tools: { tests: { runner } } } };
  const [, entry] = await policyPart(['test-runner'], project);
  const rules = Object.entries(entry?.rules ?? {}).filter(([ruleId]) => wanted.test(ruleId));
  return { ...entry, rules: Object.fromEntries(rules) };
}
