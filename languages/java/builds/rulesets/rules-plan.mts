import { writeGuardRulesets as untypedGuardRulesets } from './pmd-rulesets.mts';
import { textOf, textsOf } from '../../../../shared/values/readers.mts';
import { compilerOf } from '../typed/lint-plan.mts';
import type { RulesPlan } from './plan-file.mts';

export function writeGuardRulesets(plan: RulesPlan): string[] {
  return untypedGuardRulesets({
    reportDir: textOf(plan['reportDir']),
    testDirectories: textsOf(plan['testDirectories']),
    compiler: compilerOf(plan['compiler']),
  });
}
