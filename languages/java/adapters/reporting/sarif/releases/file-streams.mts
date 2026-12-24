import { textOf } from '../../../../../../shared/values/readers.mts';
import { javaRelease } from '../../../../builds/rulesets/pmd-rulesets.mts';
import { reportedCompiler } from '../../../../builds/typed/lint-plan.mts';
import { keepResults } from '../../../jpa/jpa-source-filters.mts';
import type { SarifLog } from '../../../jpa/jpa-types.mts';

const WITHOUT_STREAM_FINALIZERS = 12;

export function withoutIdleFileStreams(log: SarifLog, compiler: unknown): SarifLog {
  if (
    compiler === undefined ||
    javaRelease(reportedCompiler(compiler)) < WITHOUT_STREAM_FINALIZERS
  ) {
    return log;
  }
  return keepResults(log, (result) => textOf(result.ruleId) !== 'AvoidFileStream');
}
