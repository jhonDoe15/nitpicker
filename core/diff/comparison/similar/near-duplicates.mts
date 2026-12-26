import { RULE_IDS } from '../../../../shared/policy.mts';
import { required } from '../../../../shared/values/required.mts';
import { normalizeGitPath } from '../../git/normalize.mts';
import type { FindingPair, MatchedCode, TrackedFinding } from '../model/finding-types.mts';

const PREFIX = /^near-duplicate(?<run>-run)?:/u;
const BETWEEN_UNITS = /\|(?=[^|#]+#)/u;

type Unit = { readonly path: string; readonly key: string };
type Copies = {
  readonly finding: TrackedFinding;
  readonly units: readonly Unit[];
  readonly isRun: boolean;
};
type Moves = ReadonlyMap<string, string>;

function unitsOf(finding: TrackedFinding, renames: Moves): Unit[] {
  if (finding.rule !== RULE_IDS.nearDuplicate || !PREFIX.test(finding.identity)) {
    return [];
  }
  return finding.identity
    .replace(PREFIX, '')
    .split(BETWEEN_UNITS)
    .map((unit) => {
      const place = unit.indexOf('#');
      const oldPath = normalizeGitPath(unit.slice(0, place));
      const newPath = renames.get(oldPath) ?? oldPath;
      const key = JSON.stringify([
        finding.tool,
        finding.classification,
        newPath,
        unit.slice(place),
      ]);
      return { path: newPath, key };
    });
}

function copiesIn(findings: readonly TrackedFinding[], renames: Moves): Copies[] {
  return findings
    .map((finding) => ({
      finding,
      units: unitsOf(finding, renames),
      isRun: PREFIX.exec(finding.identity)?.groups?.['run'] !== undefined,
    }))
    .filter(({ units }) => units.length > 0);
}

function indexByUnit(base: readonly Copies[]): Map<string, Set<Copies>> {
  const byUnit = new Map<string, Set<Copies>>();
  for (const copies of base) {
    for (const { key } of copies.units) {
      const known = byUnit.get(key) ?? new Set<Copies>();
      byUnit.set(key, known.add(copies));
    }
  }
  return byUnit;
}

function reportedBefore({ units, isRun }: Copies, byUnit: ReadonlyMap<string, Set<Copies>>) {
  function isNamedWithAll({ key }: Unit): boolean {
    const partners = new Set(
      [...(byUnit.get(key) ?? [])].flatMap((copies) => copies.units.map((unit) => unit.key)),
    );
    return units.every((unit) => partners.has(unit.key));
  }
  const known = units.filter(isNamedWithAll);
  const isKnown = isRun ? known.length === units.length : known.length > 0;
  return isKnown
    ? byUnit.get(required(known[0], 'known copy').key)?.values().next().value
    : undefined;
}

function pairsWithoutNewCopy(head: readonly Copies[], base: readonly Copies[]): FindingPair[] {
  const byUnit = indexByUnit(base);
  return head.flatMap((copies) => {
    const before = reportedBefore(copies, byUnit);
    return before === undefined ? [] : [{ head: copies.finding, base: before.finding }];
  });
}

function pairsOfUntouchedUnits(head: readonly Copies[], base: readonly Copies[]): FindingPair[] {
  const byUnit = indexByUnit(base);
  const pairs: FindingPair[] = [];
  for (const { finding, units } of head) {
    const before = units
      .map(({ key }) => byUnit.get(key)?.values().next().value)
      .find((copies) => copies !== undefined);
    if (before === undefined) {
      continue;
    }
    pairs.push({ head: finding, base: before.finding });
    for (const { key } of before.units) {
      byUnit.get(key)?.delete(before);
    }
  }
  return pairs;
}

export function matchNearDuplicates({
  baseFindings,
  unmatchedBase,
  headFindings,
  renames,
  touchedCode,
}: {
  readonly baseFindings: readonly TrackedFinding[];
  readonly unmatchedBase: readonly TrackedFinding[];
  readonly headFindings: readonly TrackedFinding[];
  readonly renames: Moves;
  readonly touchedCode: MatchedCode | undefined;
}): FindingPair[] {
  const left = copiesIn(unmatchedBase, renames);
  const base = [...left, ...copiesIn(baseFindings, renames)];
  const head = copiesIn(headFindings, new Map());
  const known = pairsWithoutNewCopy(head, base);
  if (touchedCode === undefined) {
    return known;
  }
  const { changedLines } = touchedCode;
  const matched = new Set(known.flatMap((pair) => [pair.head, pair.base]));
  const untouched = pairsOfUntouchedUnits(
    head.filter(
      ({ finding, units }) =>
        !(matched.has(finding) || units.some(({ path }) => changedLines.has(path))),
    ),
    left.filter(({ finding }) => !matched.has(finding)),
  );
  return [...known, ...untouched];
}
