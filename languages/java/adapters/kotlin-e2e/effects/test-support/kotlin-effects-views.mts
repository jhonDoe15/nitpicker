import { fieldOf, listOf, textsOf } from '../../../../../../shared/values/readers.mts';
import { effectsSummary as untypedEffectsSummary } from '../../../effects/test-support/effects-projects.mts';

export function effectsSummary(report: unknown): string[] {
  return textsOf(untypedEffectsSummary({ violations: listOf(fieldOf(report, 'violations')) }));
}
