import type { JavaFinding } from '../../adapters/typed/java-values.mts';
import type { WideRun } from './project-wide-views.mts';
import { readRoundTripFindings } from '../../adapters/review-rules/round-trips/round-trips.mts';
import { readCopiedConstantFindings } from '../../adapters/review-rules/copied-constants/copied-constants.mts';
import { readCopyPastedTestFindings } from '../../adapters/review-rules/copy-pasted-tests/copy-pasted-tests.mts';
import { readSpringContextFindings } from '../../adapters/review-rules/spring-contexts/spring-contexts.mts';
import { readMaxValueFindings } from '../../adapters/review-rules/max-value-sums/max-value-sums.mts';
import { readStringCallFindings } from '../../adapters/review-rules/string-calls/string-calls.mts';
import { readValueCheckFindings } from '../../adapters/review-rules/value-checks/value-checks.mts';
import { readMinedFindings } from '../../adapters/review-rules/mined/mined-rules.mts';
import { readNullFallThroughFindings } from '../../adapters/review-rules/null-fall-through/null-fall-through.mts';
import { readNullableReturnFindings } from '../../adapters/review-rules/nullable-returns/nullable-returns.mts';
import { readSelfRecursionFindings } from '../../adapters/review-rules/self-recursion/self-recursion.mts';
import { readFixedDelayFindings } from '../../adapters/review-rules/fixed-delays/fixed-delays.mts';
import { readMutatingMethodFindings } from '../../adapters/review-rules/mutating-methods/mutating-methods.mts';
import { readDelegateDefaultFindings } from '../../adapters/review-rules/delegate-defaults/delegate-skips-default.mts';
import { readHiddenFieldFindings } from '../../adapters/review-rules/hidden-fields/hidden-inherited-field.mts';
import {
  ENGINE_REVIEW_RULES,
  type ReviewRow,
  reviewRows,
} from '../../adapters/review-rules/engine-rows/review-rows.mts';
import {
  engineEnvironment,
  withEngineEnvironment,
} from '../../../../shared/engine/engine-environment.config.mts';
import { withEngineSetting } from '../../../../shared/engine/setting/engine-setting.mts';

type SourceRules = (
  projectRoot: string,
  options: WideSources,
  rows: readonly ReviewRow[],
) => readonly JavaFinding[];
export type WideSources = Pick<WideRun, 'projects' | 'kotlin' | 'policy'>;

const SOURCE_RULES: readonly SourceRules[] = [
  readRoundTripFindings,
  readCopiedConstantFindings,
  readCopyPastedTestFindings,
  readSpringContextFindings,
  readMaxValueFindings,
  readStringCallFindings,
  readValueCheckFindings,
  readMinedFindings,
  readNullFallThroughFindings,
  readNullableReturnFindings,
  readSelfRecursionFindings,
  readFixedDelayFindings,
  readMutatingMethodFindings,
  readDelegateDefaultFindings,
  readHiddenFieldFindings,
];

/** The findings of the source rules, worded from rows the engine already wrote when they are given. */
export function wordedReviewFindings(
  projectRoot: string,
  options: WideSources,
  rows: readonly ReviewRow[],
): JavaFinding[] {
  return SOURCE_RULES.flatMap((read) => read(projectRoot, options, rows));
}

export function reviewRuleFindings(projectRoot: string, options: WideSources): JavaFinding[] {
  const environment = withEngineSetting(engineEnvironment(), options.policy.engineSetting);
  const rows = withEngineEnvironment(environment, () =>
    reviewRows(projectRoot, options, ENGINE_REVIEW_RULES),
  );
  return wordedReviewFindings(projectRoot, options, rows);
}
