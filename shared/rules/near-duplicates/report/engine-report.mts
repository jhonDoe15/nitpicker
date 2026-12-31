import { mkdtempSync, rmSync } from 'node:fs';
import path from 'node:path';
import { findEngine } from '../../../engine/engine-binary.mts';
import { engineEnvironment } from '../../../engine/engine-environment.config.mts';
import { readEngineLinesSync } from '../../../engine/engine-rows.mts';
import { runEngineSync } from '../../../engine/engine-run.mts';
import { noteEngineFailure, noteMissingEngine } from '../../../engine/notices/notice-scope.mts';
import { engineSettingOf } from '../../../engine/setting/engine-setting.mts';
import { writeLines } from '../../../filesystem.mts';
import { requiredSwitchCheck, type Environment } from '../../../processes/environment.mts';
import { runTemporaryFolder } from '../../../processes/run-folder/run-folder.mts';
import { RULE_IDS } from '../../../policy.mts';
import type { Finding } from '../../../values/findings.mts';
import type { FactUnit, RuleContext } from '../../facts/typed/fact-types.mts';
import { reuseFinding } from '../../reuse/reuse-finding.mts';
import type { ReuseFindingDetails } from '../../reuse/typed/reuse-types.mts';
import type { NearFinding } from '../near-types.mts';
import { treeLine } from './tree-line.mts';

const SWITCH = 'NITPICKER_NEAR_DUPLICATE_ENGINE';
const SWITCHED_OFF = `the near-duplicate engine is off (${SWITCH}=off)`;
const TIME_LIMIT_MS = 30 * 60 * 1000;
const REPORT_STEP = {
  step: 'near-duplicate-report',
  tool: 'structure',
  label: 'the near-duplicate engine',
  unchecked: 'The near-duplicate check',
  advice: 'Install or fix the engine to check them.',
};
const checkOptional = requiredSwitchCheck(SWITCH);

export type ReportLine = Omit<ReuseFindingDetails, 'key'>;
type Line = ReportLine;

const parseReport: (text: string) => Line = JSON.parse;

function parseLine(text: string): Line {
  const line = parseReport(text);
  if (typeof line.identity !== 'string') {
    throw new TypeError('the engine answered without findings: it is not the one nitpicker ships');
  }
  return line;
}

const parseJson: (text: string) => NearFinding = JSON.parse;

function parseFinding(text: string): NearFinding {
  const finding = parseJson(text);
  if (!Array.isArray(finding.units)) {
    throw new TypeError('the engine answered without matches: it is older than nitpicker');
  }
  return finding;
}

function inputLines(
  units: readonly FactUnit[],
  isExcepted: RuleContext['isExcepted'],
  options: { readonly exactCopiesReported: boolean; readonly matchesOnly?: boolean },
): string[] {
  const rows = units.flatMap(({ tree, ...header }) => {
    const excepted = isExcepted(RULE_IDS.nearDuplicate, header.file);
    return [JSON.stringify({ ...header, excepted }), treeLine(tree)];
  });
  return [JSON.stringify(options), ...rows];
}

function answerOf<Line>(
  binary: string,
  lines: () => readonly string[],
  parse: (text: string) => Line,
): Line[] {
  const folder = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-near-'));
  try {
    const input = path.join(folder, 'units.jsonl');
    const out = path.join(folder, 'out.jsonl');
    writeLines(input, lines(), (line) => line);
    const { status, stderr } = runEngineSync(
      ['near-duplicate-report', '--in', input, '--out', out],
      { binary, timeoutMs: TIME_LIMIT_MS },
    );
    if (status !== 0) {
      const ended = `near-duplicate-report ended with status ${String(status)}`;
      throw new Error(`${ended}: ${stderr.trim()}`);
    }
    return [...readEngineLinesSync(out, parse)];
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

function isSwitchedOn(environment: Environment): boolean {
  const isOn = environment[SWITCH] !== 'off';
  if (!isOn) {
    noteMissingEngine(REPORT_STEP, SWITCHED_OFF);
  }
  return isOn;
}

function engineBinary(environment: Environment): string | undefined {
  const binary = findEngine(environment);
  if (binary === undefined) {
    checkOptional(environment, 'there is no engine binary');
    if (engineSettingOf(environment) === 'off') {
      noteMissingEngine(REPORT_STEP);
    } else {
      noteEngineFailure(REPORT_STEP, 'the engine was not found, though it is not turned off');
    }
  }
  return binary;
}

function reportedOn<Line>(
  units: readonly FactUnit[],
  lines: () => readonly string[],
  parse: (text: string) => Line,
): Line[] {
  const environment = engineEnvironment();
  if (units.length === 0 || !isSwitchedOn(environment)) {
    return [];
  }
  const binary = engineBinary(environment);
  if (binary === undefined) {
    return [];
  }
  try {
    return answerOf(binary, lines, parse);
  } catch (error) {
    const reason = String(error);
    checkOptional(environment, reason, error);
    noteEngineFailure(REPORT_STEP, `the engine failed: ${reason}`);
    return [];
  }
}

function findingsOf(lines: readonly Line[], analyzerName: string): Finding[] {
  return lines.map((line) => reuseFinding(analyzerName, { key: 'nearDuplicate', ...line }));
}

export function answeredReport(lines: readonly Line[], analyzerName: string): Finding[] {
  return isSwitchedOn(engineEnvironment()) ? findingsOf(lines, analyzerName) : [];
}

/** Says that the engine answered the rest of a call but not this check, or throws where it is required. */
export function noteReportFailure(reason: string): void {
  const environment = engineEnvironment();
  if (isSwitchedOn(environment)) {
    checkOptional(environment, reason);
    noteEngineFailure(REPORT_STEP, `the engine failed: ${reason}`);
  }
}

/** Throws where this check is required, when a call that includes it got no answer. */
export function requireReport(reason: string): void {
  checkOptional(engineEnvironment(), reason);
}

export function engineReport(
  units: readonly FactUnit[],
  { analyzerName, isExcepted }: RuleContext,
  exactCopiesReported: boolean,
): Finding[] {
  const input = () => inputLines(units, isExcepted, { exactCopiesReported });
  return findingsOf(reportedOn(units, input, parseLine), analyzerName);
}

export function engineMatches(
  units: readonly FactUnit[],
  isExcepted: RuleContext['isExcepted'],
  exactCopiesReported: boolean,
): NearFinding[] {
  const options = { exactCopiesReported, matchesOnly: true };
  return reportedOn(units, () => inputLines(units, isExcepted, options), parseFinding);
}
