import { compareText } from '../../near-duplicates/tree/keys.mts';
import { present } from '../../near-duplicates/tree/nodes.mts';
import type { Finding } from '../../values/findings.mts';
import type { FactUnit, RuleContext } from '../facts/typed/fact-types.mts';
import {
  answeredReport,
  engineMatches,
  engineReport,
  type ReportLine,
} from './report/engine-report.mts';
import { identifiedUnits } from './unit-id.mts';
import type { NearFinding, NearMatch, NearPair, NearSide } from './near-types.mts';

export type NearDuplicateSearch = {
  readonly exactCopies?: 'reported' | 'left-to-duplicate-clone';
  readonly reported?: readonly ReportLine[] | undefined;
};

type MatchOptions = Pick<RuleContext, 'isExcepted'> & NearDuplicateSearch;

function sides(finding: NearFinding, units: ReadonlyMap<string, FactUnit>): NearPair {
  const located = finding.units.map((id, side): NearSide => ({ ...present(units.get(id)), side }));
  const [first, second] = finding.units
    .map((id, side) => ({ id, unit: present(located[side]) }))
    .toSorted((left, right) => compareText(right.id, left.id));
  return [present(first).unit, present(second).unit];
}

export function nearDuplicateMatches(
  units: readonly FactUnit[],
  { isExcepted, exactCopies }: MatchOptions,
): NearMatch[] {
  const byId = identifiedUnits(units);
  return engineMatches(units, isExcepted, exactCopies === 'reported').map((finding) => ({
    finding,
    pair: sides(finding, byId),
  }));
}

export function nearDuplicateFindings(
  units: readonly FactUnit[],
  context: RuleContext,
  { exactCopies, reported }: NearDuplicateSearch = {},
): Finding[] {
  return reported === undefined
    ? engineReport(units, context, exactCopies === 'reported')
    : answeredReport(reported, context.analyzerName);
}
