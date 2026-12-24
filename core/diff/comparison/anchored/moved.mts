import { addToGroup } from '../../../../shared/lists/lists.mts';
import type { FindingPair, TrackedFinding } from '../model/finding-types.mts';

function moveKeyOf(finding: TrackedFinding): string | undefined {
  const moveKey = finding.anchor?.moveKey;
  return moveKey === undefined
    ? undefined
    : JSON.stringify([finding.tool, finding.rule, finding.classification, moveKey]);
}

export function matchMovedFindings(
  headFindings: readonly TrackedFinding[],
  baseFindings: readonly TrackedFinding[],
): FindingPair[] {
  const baseByKey = new Map<string, TrackedFinding[]>();
  for (const base of baseFindings) {
    const key = moveKeyOf(base);
    if (key !== undefined) {
      addToGroup(baseByKey, key, base);
    }
  }
  return headFindings.flatMap((head) => {
    const base = baseByKey.get(moveKeyOf(head) ?? '')?.shift();
    return base === undefined ? [] : [{ head, base }];
  });
}
