import type { SarifResult } from '../../jpa/jpa-types.mts';

export function uriOf(result: SarifResult): string | undefined {
  return result.locations?.[0]?.physicalLocation?.artifactLocation?.uri;
}
