import type { Linter } from 'eslint';
import { policyPart } from '../../test-support/policy-part.mts';

const IMMUTABLE_TYPES = 'functional/prefer-immutable-types';

/** The rules for domain code that need types. */
export async function typedDomainPolicy(): Promise<Partial<Linter.RulesRecord>> {
  const entries = await policyPart(['typed']);
  return entries.find(({ rules }) => rules?.[IMMUTABLE_TYPES] !== undefined)?.rules ?? {};
}
