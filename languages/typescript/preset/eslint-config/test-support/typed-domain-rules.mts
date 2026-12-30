import type { Linter } from 'eslint';
import { policyPart } from '../../test-support/policy-part.mts';

const IMMUTABLE_TYPES = 'functional/prefer-immutable-types';

/** The rules for domain code that need types. */
export const typedDomainRules: Partial<Linter.RulesRecord> =
  (await policyPart(['typed'])).find(({ rules }) => rules?.[IMMUTABLE_TYPES] !== undefined)
    ?.rules ?? {};
