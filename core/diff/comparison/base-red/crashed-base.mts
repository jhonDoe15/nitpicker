import { RULE_CRASHED_RULE } from '../../../../shared/rules/finding-parts.mts';
import { RULE_IDS } from '../../../../shared/policy.mts';
import type { AnalyzerReport, Finding } from '../../../../shared/values/findings.mts';
import type { TouchedCode } from '../model/finding-types.mts';
import { changedByDiff } from './unknown-base.mts';

type FindingTest = (finding: Finding) => boolean;

const ANY_RULE = 'engine';
const WHOLE_PROJECT = '.';

function crashesOf(report: AnalyzerReport | undefined): Finding[] {
  return (report?.findings ?? []).filter(({ rule }) => rule === RULE_CRASHED_RULE);
}

function keyOf({ path, identity }: Finding): string {
  return `${path}\0${identity}`;
}

export function baseOnlyCrashes(
  baseReport: AnalyzerReport | undefined,
  headReport: AnalyzerReport | undefined,
): Finding[] {
  const onHead = new Set(crashesOf(headReport).map(keyOf));
  return crashesOf(baseReport).filter((crash) => !onHead.has(keyOf(crash)));
}

function covers(crash: Finding, finding: Finding): boolean {
  const rule = crash.identity.slice(crash.identity.indexOf(':') + 1);
  const isPair = rule === RULE_IDS.nearDuplicate && finding.rule === rule;
  const samePlace = crash.path === WHOLE_PROJECT || crash.path === finding.path;
  return isPair || (samePlace && (rule === ANY_RULE || rule === finding.rule));
}

export function uncheckedOnBase(
  crashes: readonly Finding[],
  touchedCode: TouchedCode | undefined,
): FindingTest | undefined {
  return crashes.length === 0
    ? undefined
    : (finding) =>
        !changedByDiff(finding, touchedCode) && crashes.some((crash) => covers(crash, finding));
}
