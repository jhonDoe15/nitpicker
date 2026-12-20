import {
  formattingOf as untypedFormattingOf,
  nitpickerCheckstyleConfig as untypedCheckstyleConfig,
  reportingCheckstyleConfig as untypedReportingConfig,
  type Formatting,
} from '../checkstyle/checkstyle-config.mts';
import { unformattedCheckstyle as untypedUnformatted } from '../../adapters/tool-config/checkstyle/unformatted-checks.mts';
import { writeGuardRulesets as untypedGuardRulesets } from './pmd-rulesets.mts';
import { textOf, textsOf } from '../../../../shared/values/readers.mts';
import { compilerOf } from '../typed/lint-plan.mts';
import type { RulesPlan } from '../engine-families/plan-file.mts';

export const nitpickerCheckstyleConfig: (bundled: string) => string = untypedCheckstyleConfig;
export const formattingOf: (javaStyle: unknown) => Formatting = untypedFormattingOf;
export const reportingCheckstyleConfig: (config: string, formatting: Formatting) => string =
  untypedReportingConfig;
export const unformattedCheckstyle: (text: string, indentation: unknown) => string =
  untypedUnformatted;
export function writeGuardRulesets(plan: RulesPlan): string[] {
  return untypedGuardRulesets({
    reportDir: textOf(plan['reportDir']),
    testDirectories: textsOf(plan['testDirectories']),
    compiler: compilerOf(plan['compiler']),
  });
}
