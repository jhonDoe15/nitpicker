import { mkdtempSync, rmSync } from 'node:fs';
import path from 'node:path';
import { findEngine } from '../../../engine/engine-binary.mts';
import { engineEnvironment } from '../../../engine/engine-environment.config.mts';
import { readEngineLinesSync } from '../../../engine/engine-rows.mts';
import { runEngineSync } from '../../../engine/engine-run.mts';
import { javascriptOracle } from '../../../engine/notices/javascript-oracle.mts';
import { noteEngineNotice } from '../../../engine/notices/notice-scope.mts';
import { writeLines } from '../../../filesystem.mts';
import { requiredSwitchCheck, type Environment } from '../../../processes/environment.mts';
import { runTemporaryFolder } from '../../../processes/run-folder/run-folder.mts';
import { RULE_IDS } from '../../../policy.mts';
import type { Finding } from '../../../values/findings.mts';
import type { FactUnit, RuleContext } from '../../facts/typed/fact-types.mts';
import { reuseFinding } from '../../reuse/reuse-finding.mts';
import type { ReuseFindingDetails } from '../../reuse/typed/reuse-types.mts';
import type { NearFinding } from '../../../near-duplicates/engine.mts';
import { unitIdOf } from '../unit-id.mts';

const SWITCH = 'NITPICKER_NEAR_DUPLICATE_ENGINE';
const TIME_LIMIT_MS = 30 * 60 * 1000;
const REPORT_STEP = {
  step: 'near-duplicate-report',
  tool: 'structure',
  label: 'JavaScript',
  unchecked: 'The near-duplicate check',
  failed: false,
  ranInstead: true,
} as const;
const checkOptional = requiredSwitchCheck(SWITCH);

type Line = Omit<ReuseFindingDetails, 'key'>;

const parseLine: (text: string) => Line = JSON.parse;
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
    return [JSON.stringify({ ...header, excepted }), JSON.stringify(tree)];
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

function reportedIn<Line>(
  binary: string,
  lines: () => readonly string[],
  parse: (text: string) => Line,
): Line[] | undefined {
  try {
    return answerOf(binary, lines, parse);
  } catch (error) {
    const reason = String(error);
    checkOptional(engineEnvironment(), reason, error);
    noteEngineNotice({ ...REPORT_STEP, reason: `the engine failed: ${reason}` });
    return undefined;
  }
}

function isSwitchedOn(environment: Environment): boolean {
  return environment[SWITCH] !== 'off' && !javascriptOracle();
}

function usableEngine(units: readonly FactUnit[]): string | undefined {
  const environment = engineEnvironment();
  const binary = findEngine(environment);
  const isUsable =
    isSwitchedOn(environment) &&
    units.length > 0 &&
    new Set(units.map(unitIdOf)).size === units.length;
  return isUsable ? binary : undefined;
}

/** The findings of report lines that an engine run has already written, such as `typescript-functions`. */
export function answeredReport(reported: unknown, analyzerName: string): Finding[] | undefined {
  if (!Array.isArray(reported) || !isSwitchedOn(engineEnvironment())) {
    return undefined;
  }
  const lines: readonly Line[] = reported;
  return lines.map((line) => reuseFinding(analyzerName, { key: 'nearDuplicate', ...line }));
}

export function engineReport(
  units: readonly FactUnit[],
  { analyzerName, isExcepted }: RuleContext,
  exactCopiesReported: boolean,
): Finding[] | undefined {
  const binary = usableEngine(units);
  if (binary === undefined) {
    return undefined;
  }
  const input = () => inputLines(units, isExcepted, { exactCopiesReported });
  const lines = reportedIn(binary, input, parseLine);
  return lines?.map((line) => reuseFinding(analyzerName, { key: 'nearDuplicate', ...line }));
}

export function engineMatches(
  units: readonly FactUnit[],
  isExcepted: RuleContext['isExcepted'],
  exactCopiesReported: boolean,
): NearFinding[] | undefined {
  const binary = usableEngine(units);
  if (binary === undefined) {
    return undefined;
  }
  const options = { exactCopiesReported, matchesOnly: true };
  return reportedIn(binary, () => inputLines(units, isExcepted, options), parseFinding);
}
