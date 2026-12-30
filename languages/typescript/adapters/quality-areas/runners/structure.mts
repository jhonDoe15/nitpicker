import { baselinePathsOf } from '../../../../../shared/rules/facts/baseline.mts';
import { structureFindings } from '../../../preset/structure/structure-findings.mts';
import type { Finding } from '../../static-checks/shared.mts';
import type { QualityAreaOptions } from '../typed/area-types.mts';
import { runTypedStructure } from './program/typed-structure.mts';

export async function runStructure(options: QualityAreaOptions): Promise<Finding[]> {
  const typed = await runTypedStructure(options);
  const request = { ...options, baselinePaths: baselinePathsOf(options) };
  return [...structureFindings(request, options.environment), ...typed];
}
