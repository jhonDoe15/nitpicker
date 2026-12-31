import { baselinePathsOf } from '../../../../../shared/rules/facts/baseline.mts';
import { structureFindings } from '../../../preset/structure/structure-findings.mts';
import type { Finding } from '../../static-checks/shared.mts';
import type { QualityAreaOptions } from '../typed/area-types.mts';
import { withTypedFacts } from './program/typed-facts.mts';

export function runStructure(options: QualityAreaOptions): Finding[] {
  const baselinePaths = baselinePathsOf(options);
  return withTypedFacts(options, (typed) =>
    structureFindings({ ...options, baselinePaths, typed }, options.environment),
  );
}
