import type { Finding } from '../../../../../shared/values/findings.mts';
import { readEffectsReport } from '../effects-findings.mts';

export function readEffectsFindings(
  reportRoot: string,
  options: Parameters<typeof readEffectsReport>[1],
): Finding[] {
  return readEffectsReport(reportRoot, options).findings.map((finding) => {
    const kept = { ...finding };
    Reflect.deleteProperty(kept, 'firstLine');
    return kept;
  });
}
