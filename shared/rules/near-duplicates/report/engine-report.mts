import { mkdtempSync, rmSync } from 'node:fs';
import path from 'node:path';
import { findEngine } from '../../../engine/engine-binary.mts';
import { engineEnvironment } from '../../../engine/engine-environment.config.mts';
import { readEngineLinesSync } from '../../../engine/engine-rows.mts';
import { runEngineSync } from '../../../engine/engine-run.mts';
import { javascriptOracle } from '../../../engine/notices/javascript-oracle.mts';
import { writeLines } from '../../../filesystem.mts';
import { runTemporaryFolder } from '../../../processes/run-folder/run-folder.mts';
import { RULE_IDS } from '../../../policy.mts';
import type { Finding } from '../../../values/findings.mts';
import type { FactUnit, RuleContext } from '../../facts/typed/fact-types.mts';
import { reuseFinding } from '../../reuse/reuse-finding.mts';
import type { ReuseFindingDetails } from '../../reuse/typed/reuse-types.mts';
import { unitIdOf } from '../unit-id.mts';

const SWITCH = 'NITPICKER_NEAR_DUPLICATE_ENGINE';
const TIME_LIMIT_MS = 30 * 60 * 1000;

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

function reportedIn(binary: string, lines: readonly string[]): Line[] | undefined {
  const folder = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-near-'));
  try {
    const input = path.join(folder, 'units.jsonl');
    const out = path.join(folder, 'out.jsonl');
    writeLines(input, lines, (line) => line);
    const { status } = runEngineSync(['near-duplicate-report', '--in', input, '--out', out], {
      binary,
      timeoutMs: TIME_LIMIT_MS,
    });
    return status === 0 ? [...readEngineLinesSync(out, parseLine)] : undefined;
  } catch {
    return undefined;
  } finally {
    rmSync(folder, { recursive: true, force: true });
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
  const lines = reportedIn(binary, inputLines(units, isExcepted, exactCopiesReported));
  return lines?.map((line) => reuseFinding(analyzerName, { key: 'nearDuplicate', ...line }));
}
