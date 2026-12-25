import { findNearDuplicates } from '../../near-duplicates/engine.mts';
import type { ProveLogic, SkippedPair } from '../../near-duplicates/engine.mts';
import { wholeMatchCheck } from '../../near-duplicates/whole-match.mts';
import { compareText } from '../../near-duplicates/tree/keys.mts';
import { RULE_IDS } from '../../policy.mts';
import { skippedPairFindings } from '../crashes/skipped-pairs.mts';
import { isLeftToCloneAnalyzer } from './clones/clone-analyzer.mts';
import { copyGroups, type CopyCheck } from './groups/copy-groups.mts';
import { groupFinding } from './report/group-finding.mts';
import { unitIdOf } from './unit-id.mts';
import { isObjectContractBoilerplate } from './object-contract.mts';
import { isKeptApart } from './apart/kept-apart.mts';
import { isSeparateRustPair } from './rust/separate-items.mts';
import { isTypeSpecialized } from './type-families.mts';
import { present } from '../../near-duplicates/tree/nodes.mts';
import type { Finding } from '../../values/findings.mts';
import type { FactUnit, RuleContext } from '../facts/typed/fact-types.mts';
import type { NearFinding, NearMatch, NearPair, NearSide } from './near-types.mts';

function sides(finding: NearFinding, units: ReadonlyMap<string, FactUnit>): NearPair {
  const located = finding.units.map((id, side): NearSide => ({ ...present(units.get(id)), side }));
  const [first, second] = located.toSorted((left, right) =>
    compareText(unitIdOf(right), unitIdOf(left)),
  );
  return [present(first), present(second)];
}

function warnOfSkipped(failed: readonly SkippedPair[]): void {
  const [first] = failed;
  if (first !== undefined) {
    process.emitWarning(
      `The near-duplicate check skipped ${String(failed.length)} pair(s) it could not compare. ` +
        `The first is ${first.units.join(' and ')}: ${first.reason}`,
    );
  }
}

export type NearDuplicateSearch = {
  readonly search?: typeof findNearDuplicates;
  readonly proveLogic?: ProveLogic | undefined;
  readonly withoutEngine?: 'notice' | 'javascript';
  readonly exactCopies?: 'reported' | 'left-to-duplicate-clone';
  readonly onSkipped?: (skipped: SkippedPair) => void;
};

type MatchOptions = Pick<RuleContext, 'isExcepted'> & NearDuplicateSearch;

function isReported(match: NearMatch, { isExcepted, exactCopies }: MatchOptions): boolean {
  const { finding, pair } = match;
  return !(
    (exactCopies !== 'reported' && isLeftToCloneAnalyzer(finding, pair)) ||
    isTypeSpecialized(finding, pair) ||
    isObjectContractBoilerplate(finding, pair) ||
    isKeptApart(match) ||
    pair.some(({ file }) => isExcepted(RULE_IDS.nearDuplicate, file)) ||
    isSeparateRustPair(match)
  );
}

function identifiedUnits(units: readonly FactUnit[]) {
  return new Map(units.map((unit) => [unitIdOf(unit), { ...unit, id: unitIdOf(unit) }]));
}

export function nearDuplicateMatches(
  units: readonly FactUnit[],
  options: MatchOptions,
): NearMatch[] {
  const byId = identifiedUnits(units);
  const failed: SkippedPair[] = [];
  const identified = units.map((unit) => ({ ...unit, id: unitIdOf(unit) }));
  const findings = (options.search ?? findNearDuplicates)(identified, {
    onSkipped: (skipped) => failed.push(skipped),
    proveLogic: options.proveLogic,
    withoutEngine: options.withoutEngine ?? 'javascript',
  });
  if (options.onSkipped === undefined) {
    warnOfSkipped(failed);
  } else {
    for (const skipped of failed) {
      options.onSkipped(skipped);
    }
  }
  return findings
    .map((finding) => ({ finding, pair: sides(finding, byId) }))
    .filter((match) => isReported(match, options));
}

function copyCheck(units: readonly FactUnit[], options: MatchOptions): CopyCheck {
  const byId = identifiedUnits(units);
  const wholeMatch = wholeMatchCheck();
  const withClones = { ...options, exactCopies: 'reported' } as const;
  return (first, other) => {
    const finding = wholeMatch(present(byId.get(first)), present(byId.get(other)));
    const match = finding && { finding, pair: sides(finding, byId) };
    return match !== undefined && isReported(match, withClones) ? match : undefined;
  };
}

export function nearDuplicateFindings(
  units: readonly FactUnit[],
  { analyzerName, isExcepted }: RuleContext,
  search: NearDuplicateSearch = {},
): Finding[] {
  const options = { ...search, isExcepted };
  const skipped: SkippedPair[] = [];
  const matches = nearDuplicateMatches(units, {
    ...options,
    onSkipped: (pair) => skipped.push(pair),
  });
  return [
    ...copyGroups(matches, copyCheck(units, options)).map((group) =>
      groupFinding(group, analyzerName),
    ),
    ...skippedPairFindings(skipped, { analyzerName, isExcepted }),
  ];
}
