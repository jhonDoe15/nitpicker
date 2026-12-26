import { RULE_CRASHED_RULE } from '../../../../shared/rules/finding-parts.mts';
import { ENGINE_UNAVAILABLE_RULE } from '../../../../shared/engine/notices/engine-notices.mts';
import { RULE_IDS } from '../../../../shared/policy.mts';
import type { AnalyzerReport, Finding } from '../../../../shared/values/findings.mts';
import type { TouchedCode } from '../model/finding-types.mts';
import type { Moves } from '../moved-names/declared/move-types.mts';
import { changedByDiff } from './unknown-base.mts';

type FindingTest = (finding: Finding) => boolean;

const ANY_RULE = 'engine';
const PROJECT = 'the project';
const WHOLE_PROJECT: readonly string[] = ['.', PROJECT];
const MODULE = 'module ';

function crashesOf(report: AnalyzerReport | undefined): Finding[] {
  return (report?.findings ?? []).filter(
    ({ rule, classification }) =>
      (rule === RULE_CRASHED_RULE || rule === ENGINE_UNAVAILABLE_RULE) &&
      classification === 'tool-error',
  );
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

function coversTool(crash: Finding, where: string, finding: Finding): boolean {
  const inPlace = where === PROJECT || finding.path.startsWith(`${where.slice(MODULE.length)}/`);
  return inPlace && finding.tool === crash.tool;
}

function namesNoRule(rule: string): boolean {
  return rule === PROJECT || rule.startsWith(MODULE);
}

function coversPair(rule: string, finding: Finding): boolean {
  return finding.rule === RULE_IDS.nearDuplicate && (rule === finding.rule || rule === ANY_RULE);
}

function coversPlace(path: string, rule: string, finding: Finding): boolean {
  const samePlace = WHOLE_PROJECT.includes(path) || path === finding.path;
  return samePlace && (rule === ANY_RULE || rule === finding.rule);
}

function covers(crash: Finding, finding: Finding, renames: Moves | undefined): boolean {
  if (crash.rule === ENGINE_UNAVAILABLE_RULE) {
    return finding.tool === crash.tool;
  }
  const rule = crash.identity.slice(crash.identity.indexOf(':') + 1);
  if (namesNoRule(rule)) {
    return coversTool(crash, rule, finding);
  }
  const path = renames?.get(crash.path) ?? crash.path;
  return coversPair(rule, finding) || coversPlace(path, rule, finding);
}

export function uncheckedOnBase(
  crashes: readonly Finding[],
  touchedCode: TouchedCode | undefined,
  renames: Moves | undefined,
): FindingTest | undefined {
  return crashes.length === 0
    ? undefined
    : (finding) =>
        !changedByDiff(finding, touchedCode) &&
        crashes.some((crash) => covers(crash, finding, renames));
}
