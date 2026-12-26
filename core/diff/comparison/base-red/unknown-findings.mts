import {
  headTestFailuresOf as headTestFailures,
  mutationFailuresOf as mutationFailures,
  unknownMutantsFor as unknownMutants,
  unknownOnBaseFor as unknownOnBase,
} from './unknown-base.mts';
import { baseOnlyCrashes, uncheckedOnBase } from './crashed-base.mts';
import type { TouchedCode } from '../model/finding-types.mts';
import type { Moves } from '../moved-names/declared/move-types.mts';
import type { AnalyzerReport, Finding } from '../../../../shared/values/findings.mts';

type FindingTest = (finding: Finding) => boolean;

type ReportsRun = { readonly reports: ReadonlyMap<string, AnalyzerReport> };

function eitherOf(
  first: FindingTest | undefined,
  second: FindingTest | undefined,
): FindingTest | undefined {
  return first === undefined || second === undefined
    ? (first ?? second)
    : (finding) => first(finding) || second(finding);
}

export function unknownOnBaseOf({
  name,
  baseRun,
  headRun,
  touchedCode,
  unknownFailures,
  baseToHeadRenames,
}: {
  readonly name: string;
  readonly baseRun: ReportsRun;
  readonly headRun?: ReportsRun | undefined;
  readonly touchedCode?: TouchedCode | undefined;
  readonly unknownFailures: readonly Finding[] | undefined;
  readonly baseToHeadRenames?: Moves | undefined;
}): FindingTest | undefined {
  const crashes = baseOnlyCrashes(baseRun.reports.get(name), headRun?.reports.get(name));
  return eitherOf(
    eitherOf(
      unknownFailures === undefined ? undefined : unknownOnBase(unknownFailures, touchedCode),
      unknownMutants(mutationFailures(baseRun.reports.get(name)), touchedCode),
    ),
    uncheckedOnBase(crashes, touchedCode, baseToHeadRenames),
  );
}

function withoutUnmeasured(
  findings: readonly Finding[],
  unmeasured: FindingTest | undefined,
): readonly Finding[] {
  return unmeasured === undefined ? findings : findings.filter((finding) => !unmeasured(finding));
}

export function withoutUnmeasuredMutants(
  baseFindings: readonly Finding[],
  { name, headRun }: { readonly name: string; readonly headRun: ReportsRun },
): readonly Finding[] {
  const headReport = headRun.reports.get(name);
  return withoutUnmeasured(
    baseFindings,
    eitherOf(
      unknownMutants(mutationFailures(headReport)),
      unknownOnBase(headTestFailures(headReport, name), undefined),
    ),
  );
}

export function withoutHeadUnmeasured(
  headFindings: readonly Finding[],
  { name, headRun }: { readonly name: string; readonly headRun: ReportsRun },
): readonly Finding[] {
  return withoutUnmeasured(
    headFindings,
    unknownOnBase(headTestFailures(headRun.reports.get(name), name), undefined),
  );
}
