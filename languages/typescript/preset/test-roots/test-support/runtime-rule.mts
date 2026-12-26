import { RuleTester, type Rule } from 'eslint';
import { afterAll, afterEach, beforeAll, beforeEach, describe, it } from 'vitest';
import { askedRule } from '../../eslint-plugin/test-support/engine-cases/asked/asked-rule.mts';

export function productionRuntimeRule(): Rule.RuleModule {
  Object.assign(RuleTester, {
    afterAll,
    afterEach,
    beforeAll,
    beforeEach,
    describe,
    it,
    itOnly: it.only,
  });
  return askedRule('test-must-use-production-runtime');
}
