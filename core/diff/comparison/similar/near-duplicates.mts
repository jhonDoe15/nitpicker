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

type Pairing = {
  readonly baseFindings: readonly TrackedFinding[];
  readonly headFindings: readonly TrackedFinding[];
  readonly isTouched: (finding: TrackedFinding) => boolean;
};

function headsByPartner(headFindings: readonly TrackedFinding[]) {
  const byUnit = new Map<string, Map<string, TrackedFinding>>();
  const sides = headFindings.flatMap((head) => {
    const keys = unitsOf(head).map(({ key }) => key);
    return keys.flatMap((unit) =>
      keys.filter((key) => key !== unit).map((partner) => ({ unit, partner, head })),
    );
  });
  for (const { unit, partner, head } of sides) {
    const heads = byUnit.get(unit) ?? new Map<string, TrackedFinding>();
    byUnit.set(unit, heads.set(partner, head));
  }
  return byUnit;
}

function pairsJoinedByAnotherCopy({
  baseFindings,
  headFindings,
  isTouched,
}: Pairing): FindingPair[] {
  const byUnit = headsByPartner(headFindings);
  const used = new Set<TrackedFinding>();
  const pairs: FindingPair[] = [];
  for (const base of baseFindings.filter((finding) => !isTouched(finding))) {
    const [first, second] = unitsOf(base).map(({ key }) => byUnit.get(key));
    const [, head] =
      [...(second ?? [])].find(
        ([partner, finding]) => first?.has(partner) === true && !used.has(finding),
      ) ?? [];
    if (head !== undefined) {
      used.add(head);
      pairs.push({ head, base });
    }
  }
  return pairs;
}

function pairsOfUntouchedUnits({ baseFindings, headFindings, isTouched }: Pairing): FindingPair[] {
  const byUnit = indexByUnit(baseFindings);
  const pairs: FindingPair[] = [];
  for (const head of headFindings.filter((finding) => !isTouched(finding))) {
    const base = unitsOf(head)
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
  const { changedLines } = touchedCode;
  function isTouched(finding: TrackedFinding): boolean {
    return unitsOf(finding).some(({ path }) => changedLines.has(path));
  }
  const joined = pairsJoinedByAnotherCopy({ baseFindings, headFindings, isTouched });
  const matched = new Set(joined.flatMap(({ head, base }) => [head, base]));
  const untouched = pairsOfUntouchedUnits({
    baseFindings: baseFindings.filter((finding) => !matched.has(finding)),
    headFindings: headFindings.filter((finding) => !matched.has(finding)),
    isTouched,
  });
  return [...joined, ...untouched];
}
