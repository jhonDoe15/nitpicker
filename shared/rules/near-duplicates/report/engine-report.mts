import { mkdtempSync, rmSync } from 'node:fs';
import path from 'node:path';
import { findEngine } from '../../../engine/engine-binary.mts';
import { engineEnvironment } from '../../../engine/engine-environment.config.mts';
import { readEngineLinesSync } from '../../../engine/engine-rows.mts';
import { runEngineSync } from '../../../engine/engine-run.mts';
import { javascriptOracle } from '../../../engine/notices/javascript-oracle.mts';
import { noteEngineFailure } from '../../../engine/notices/notice-scope.mts';
import { writeLines } from '../../../filesystem.mts';
import { requiredSwitchCheck } from '../../../processes/environment.mts';
import { runTemporaryFolder } from '../../../processes/run-folder/run-folder.mts';
import { RULE_IDS } from '../../../policy.mts';
import type { Finding } from '../../../values/findings.mts';
import type { FactUnit, RuleContext } from '../../facts/typed/fact-types.mts';
import { reuseFinding } from '../../reuse/reuse-finding.mts';
import type { ReuseFindingDetails } from '../../reuse/typed/reuse-types.mts';
import { unitIdOf } from '../unit-id.mts';

const SWITCH = 'NITPICKER_NEAR_DUPLICATE_ENGINE';
const TIME_LIMIT_MS = 30 * 60 * 1000;
const REPORT_STEP = {
  step: 'near-duplicate-report',
  tool: 'structure',
  label: 'the JavaScript near-duplicate check',
  unchecked: 'The near-duplicate check',
};
const checkOptional = requiredSwitchCheck(SWITCH);

type Line = Omit<ReuseFindingDetails, 'key'>;

const parseLine: (text: string) => Line = JSON.parse;

function inputLines(
  units: readonly FactUnit[],
  isExcepted: RuleContext['isExcepted'],
  exactCopiesReported: boolean,
): string[] {
  const rows = units.flatMap(({ tree, ...header }) => {
    const excepted = isExcepted(RULE_IDS.nearDuplicate, header.file);
    return [JSON.stringify({ ...header, excepted }), JSON.stringify(tree)];
  });
  return [JSON.stringify({ exactCopiesReported }), ...rows];
}

function answerOf(binary: string, lines: () => readonly string[]): Line[] {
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
    return [...readEngineLinesSync(out, parseLine)];
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

function reportedIn(binary: string, lines: () => readonly string[]): Line[] | undefined {
  try {
    return answerOf(binary, lines);
  } catch (error) {
    const reason = String(error);
    checkOptional(engineEnvironment(), reason, error);
    noteEngineFailure(REPORT_STEP, `the engine failed: ${reason}`);
    return undefined;
  }
}

export function engineReport(
  units: readonly FactUnit[],
  { analyzerName, isExcepted }: RuleContext,
  exactCopiesReported: boolean,
): Finding[] | undefined {
  const environment = engineEnvironment();
  const binary = findEngine(environment);
  const isUsable =
    binary !== undefined &&
    environment[SWITCH] !== 'off' &&
    !javascriptOracle() &&
    units.length > 0 &&
    new Set(units.map(unitIdOf)).size === units.length;
  if (!isUsable) {
    return undefined;
  }
  const lines = reportedIn(binary, () => inputLines(units, isExcepted, exactCopiesReported));
  return lines?.map((line) => reuseFinding(analyzerName, { key: 'nearDuplicate', ...line }));
}
