import type { FailureMessageCase } from './case-types.mts';

type Policy = () => Promise<unknown>;

function isPolicy(config: unknown): config is Policy {
  return typeof config === 'function';
}

/** The cases with their configs. A part of the lint policy that several cases name as a function is read once. */
export async function withPolicies(
  cases: readonly FailureMessageCase[],
): Promise<FailureMessageCase[]> {
  const policies = [...new Set(cases.map(({ config }) => config).filter(isPolicy))];
  const read = await Promise.all(policies.map(async (policy) => [policy, await policy()] as const));
  const configs = new Map<unknown, unknown>(read);
  return cases.map((each) => ({ ...each, config: configs.get(each.config) ?? each.config }));
}
