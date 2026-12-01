import { RULE_IDS } from '../../../../shared/policy.mts';
import { normalizeGitPath } from '../../git/normalize.mts';
import type { FindingPair, MatchedCode, TrackedFinding } from '../model/finding-types.mts';

const PAIR = /^near-duplicate:([^#|]+)#([^|]+)\|([^#|]+)#([^|]+)$/u;

function unitsOf(finding: TrackedFinding) {
  const [, firstPath, firstName, secondPath, secondName] =
    (finding.rule === RULE_IDS.nearDuplicate && PAIR.exec(finding.identity)) || [];
  if (firstPath === undefined || secondPath === undefined) {
    return [];
  }
  return [
    { path: normalizeGitPath(firstPath), name: firstName },
    { path: normalizeGitPath(secondPath), name: secondName },
  ].map(({ path, name }) => ({
    path,
    key: JSON.stringify([finding.tool, finding.classification, path, name]),
  }));
}

function indexByUnit(baseFindings: readonly TrackedFinding[]) {
  const byUnit = new Map<string, Set<TrackedFinding>>();
  for (const base of baseFindings) {
    for (const { key } of unitsOf(base)) {
      const findings = byUnit.get(key) ?? new Set<TrackedFinding>();
      findings.add(base);
      byUnit.set(key, findings);
    }
  }
  return byUnit;
}

export function matchNearDuplicatePairs({
  baseFindings,
  headFindings,
  touchedCode,
}: {
  readonly baseFindings: readonly TrackedFinding[];
  readonly headFindings: readonly TrackedFinding[];
  readonly touchedCode: MatchedCode | undefined;
}): FindingPair[] {
  if (touchedCode === undefined) {
    return [];
  }
  const byUnit = indexByUnit(baseFindings);
  const pairs: FindingPair[] = [];
  for (const head of headFindings) {
    const units = unitsOf(head);
    if (units.some(({ path }) => touchedCode.changedLines.has(path))) {
      continue;
    }
    const base = units
      .map(({ key }) => byUnit.get(key)?.values().next().value)
      .find((finding) => finding !== undefined);
    if (base === undefined) {
      continue;
    }
    pairs.push({ head, base });
    for (const { key } of unitsOf(base)) {
      byUnit.get(key)?.delete(base);
    }
  }
  return pairs;
}
