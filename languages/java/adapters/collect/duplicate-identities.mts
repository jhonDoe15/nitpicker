import { comparisonKey as comparisonKey } from '../../../../core/diff/comparison/fingerprint.mts';
import type { TrackedFinding } from '../../../../core/diff/comparison/model/finding-types.mts';

function warnOfRepeats(
  repeats: Iterable<{ place: string; count: number }>,
  snapshot: string,
  warn: (message: string) => void,
): void {
  for (const { place, count } of repeats) {
    const findingsText = count === 1 ? 'finding' : 'findings';
    warn(
      `${snapshot}: left ${String(count)} ${findingsText} of ${place} out of the comparison ` +
        'because each repeated the identity of another finding.',
    );
  }
}

export function withoutDuplicateIdentities(
  findings: readonly TrackedFinding[],
  snapshot: string,
  warn: (message: string) => void,
): TrackedFinding[] {
  const seen = new Set<string>();
  const dropped = new Map<string, { place: string; count: number }>();
  const kept: TrackedFinding[] = [];
  for (const finding of findings) {
    const key = comparisonKey(finding);
    if (seen.has(key)) {
      const { tool, rule, path } = finding;
      const origin = JSON.stringify([tool, rule, path]);
      const count = (dropped.get(origin)?.count ?? 0) + 1;
      dropped.set(origin, { place: `${tool}/${rule} at ${path}`, count });
    } else {
      seen.add(key);
      kept.push(finding);
    }
  }
  warnOfRepeats(dropped.values(), snapshot, warn);
  return kept;
}
