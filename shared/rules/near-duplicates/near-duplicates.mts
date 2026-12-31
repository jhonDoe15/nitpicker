import { findNearDuplicates } from '../../near-duplicates/engine.mts';
import type { ProveLogic, SkippedPair } from '../../near-duplicates/engine.mts';
import type { SearchedSets } from '../../near-duplicates/engine-search.mts';
import { wholeMatchCheck } from '../../near-duplicates/whole-match.mts';
import { compareText } from '../../near-duplicates/tree/keys.mts';
import { RULE_IDS } from '../../policy.mts';
import { skippedPairFindings } from '../crashes/skipped-pairs.mts';
import { isLeftToCloneAnalyzer } from './clones/clone-analyzer.mts';
import { copyGroups, type CopyCheck } from './groups/copy-groups.mts';
import { answeredReport, engineMatches, engineReport } from './report/engine-report.mts';
import { groupFinding } from './report/group-finding.mts';
import { unitIdOf } from './unit-id.mts';
import { isObjectContractBoilerplate } from './object-contract.mts';
import { onlyFillsFields } from './bodies/field-stores.mts';
import { areOverloadsThatPassOn } from './bodies/overloads.mts';
import { onlyPassOnCall } from './bodies/plain-calls.mts';
import { isOtherVersion } from './versions/version-folders.mts';
import { versionModuleFindings } from './versions/version-modules.mts';
import { withoutOlderVersions } from './versions/version-twins.mts';
import { isKeptApart } from './apart/kept-apart.mts';
import { isSeparateRustPair } from './rust/separate-items.mts';
import { isTypeSpecialized } from './type-families.mts';
import { present } from '../../near-duplicates/tree/nodes.mts';
import type { Finding } from '../../values/findings.mts';
import type { FactUnit, RuleContext } from '../facts/typed/fact-types.mts';
import type { NearFinding, NearMatch, NearPair, NearSide } from './near-types.mts';

const NOT_SHARED = [
  isKeptApart,
  onlyPassOnCall,
  onlyFillsFields,
  areOverloadsThatPassOn,
  isSeparateRustPair,
];
const WITH_CLONES = { exactCopies: 'reported' } as const;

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
  readonly searched?: SearchedSets | undefined;
  readonly reported?: unknown;
};

type MatchOptions = Pick<RuleContext, 'isExcepted'> & NearDuplicateSearch;

function isCopy(match: NearMatch, { isExcepted, exactCopies }: MatchOptions): boolean {
  const { finding, pair } = match;
  return !(
    (exactCopies !== WITH_CLONES.exactCopies && isLeftToCloneAnalyzer(finding, pair)) ||
    isTypeSpecialized(finding, pair) ||
    isObjectContractBoilerplate(finding, pair) ||
    pair.some(({ file }) => isExcepted(RULE_IDS.nearDuplicate, file)) ||
    NOT_SHARED.some((isLeftOut) => isLeftOut(match))
  );
}

function isReported(match: NearMatch, options: MatchOptions): boolean {
  return isCopy(match, options) && !isOtherVersion(match.pair);
}

function identifiedUnits(units: readonly FactUnit[]) {
  return new Map(units.map((unit) => [unitIdOf(unit), { ...unit, id: unitIdOf(unit) }]));
}

function allMatches(units: readonly FactUnit[], options: MatchOptions): NearMatch[] {
  const byId = identifiedUnits(units);
  const failed: SkippedPair[] = [];
  const identified = units.map((unit) => ({ ...unit, id: unitIdOf(unit) }));
  const findings = (options.search ?? findNearDuplicates)(identified, {
    onSkipped: (skipped) => failed.push(skipped),
    proveLogic: options.proveLogic,
    withoutEngine: options.withoutEngine ?? 'javascript',
    searched: options.searched,
  });
  if (options.onSkipped === undefined) {
    warnOfSkipped(failed);
  } else {
    for (const skipped of failed) {
      options.onSkipped(skipped);
    }
  }
  return findings.map((finding) => ({ finding, pair: sides(finding, byId) }));
}

export function nearDuplicateMatches(
  units: readonly FactUnit[],
  options: MatchOptions,
): NearMatch[] {
  const byId = identifiedUnits(units);
  const staysHere =
    options.search !== undefined ||
    options.proveLogic !== undefined ||
    options.searched !== undefined;
  const exactCopiesReported = options.exactCopies === WITH_CLONES.exactCopies;
  const found = staysHere
    ? undefined
    : engineMatches(units, options.isExcepted, exactCopiesReported);
  return (
    found?.map((finding) => ({ finding, pair: sides(finding, byId) })) ??
    allMatches(units, options).filter((match) => isReported(match, options))
  );
}

function versionCopies(matches: readonly NearMatch[], options: MatchOptions): NearMatch[] {
  const withClones = { ...options, ...WITH_CLONES };
  return matches.filter(
    (match) =>
      match.finding.run === undefined && isOtherVersion(match.pair) && isCopy(match, withClones),
  );
}

function wholeCopyCheck(units: readonly FactUnit[]): CopyCheck {
  const byId = identifiedUnits(units);
  const wholeMatch = wholeMatchCheck();
  return (first, other) => {
    const finding = wholeMatch(present(byId.get(first)), present(byId.get(other)));
    return finding && { finding, pair: sides(finding, byId) };
  };
}

function javascriptFindings(
  units: readonly FactUnit[],
  { analyzerName, isExcepted }: RuleContext,
  search: NearDuplicateSearch,
): Finding[] {
  const options = { ...search, isExcepted };
  const skipped: SkippedPair[] = [];
  const matches = allMatches(units, { ...options, onSkipped: (pair) => skipped.push(pair) });
  const reported = matches.filter((match) => isReported(match, options));
  const wholeCopy = wholeCopyCheck(units);
  function isWholeCopy(first: string, other: string): boolean {
    return wholeCopy(first, other) !== undefined;
  }
  const groups = copyGroups(withoutOlderVersions(reported, isWholeCopy), (first, other) => {
    const match = wholeCopy(first, other);
    return match && isReported(match, { ...options, ...WITH_CLONES }) ? match : undefined;
  });
  return [
    ...versionModuleFindings(versionCopies(matches, options), analyzerName),
    ...groups.map((group) => groupFinding(group, analyzerName)),
    ...skippedPairFindings(skipped, { analyzerName, isExcepted }),
  ];
}

export function nearDuplicateFindings(
  units: readonly FactUnit[],
  context: RuleContext,
  search: NearDuplicateSearch = {},
): Finding[] {
  const staysHere =
    search.search !== undefined || search.proveLogic !== undefined || search.searched !== undefined;
  const exactCopiesReported = search.exactCopies === WITH_CLONES.exactCopies;
  const reported =
    answeredReport(search.reported, context.analyzerName) ??
    (staysHere ? undefined : engineReport(units, context, exactCopiesReported));
  return reported ?? javascriptFindings(units, context, search);
}
