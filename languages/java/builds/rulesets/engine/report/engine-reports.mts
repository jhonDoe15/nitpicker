import { rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import type { EngineFinding as Row } from '../../../../../../shared/engine/engine-rows.mts';
import { engineFindingOf } from '../../../../../../shared/engine/engine-rows.mts';
import { clearEngineNotice } from '../../../../../../shared/engine/notices/engine-notices.mts';
import { fieldOf, listOf, textsOf } from '../../../../../../shared/values/readers.mts';
import { ENGINE_ONLY_RULES } from '../arguments/rule-arguments.mts';
import { CONTEXT_MARKS, withoutContextMarks } from '../marks/context-marks.mts';
import { ENGINE_FALLBACK } from '../pmd-fallback.mts';
import { crashLog, isCrashed, ruleNameOf, sarifOf } from '../pmd-render.mts';
import { ruleLevel } from '../pmd-rule-parts.mts';
import type { Split } from '../pmd-splits.mts';

export const ENGINE_SARIF = 'pmd-engine.sarif';
export const ENGINE_LOG = 'pmd-engine-log.txt';
export const ENGINE_REPORT = 'pmd-engine-report.json';

export const PMD_STEP = {
  step: 'pmd',
  tool: 'pmd',
  label: 'PMD',
  unchecked: "nitpicker's PMD rules that run on the engine",
};

export const ENGINE_ONLY_STEP = {
  ...PMD_STEP,
  step: 'pmd-engine-only',
  unchecked: `The Java rules that only the engine has (${[...ENGINE_ONLY_RULES].join(', ')})`,
  advice: 'PMD has no such rules; install or fix the engine to check them.',
};

export function writeEngineReports(
  reportDir: string,
  rows: readonly Row[],
  splits: ReadonlyMap<string, Split>,
): void {
  const levels = new Map(
    [...splits.values()].flatMap(({ onEngine }) =>
      onEngine.map((rule) => [rule.name, ruleLevel(rule)] as const),
    ),
  );
  writeFileSync(
    path.join(reportDir, ENGINE_SARIF),
    sarifOf(
      rows.filter((row) => !isCrashed(row)),
      levels,
    ),
  );
  writeFileSync(path.join(reportDir, ENGINE_LOG), crashLog(rows.filter(isCrashed)));
}

/** The rows of the rules PMD does not have; a rule of the rulesets with the same name is not one. */
export function engineOnlyRows(rows: readonly Row[], splits: ReadonlyMap<string, Split>): Row[] {
  const shared = new Set(
    [...splits.values()].flatMap(({ onEngine }) => onEngine).map(({ name }) => name),
  );
  return rows
    .filter((row) => ENGINE_ONLY_RULES.has(ruleNameOf(row)))
    .filter((row) => !shared.has(ruleNameOf(row)));
}

export function withoutEngineReports(reportDir: string): void {
  for (const name of [ENGINE_SARIF, ENGINE_LOG, ENGINE_REPORT, ENGINE_FALLBACK, CONTEXT_MARKS]) {
    rmSync(path.join(reportDir, name), { force: true });
  }
  for (const { step } of [PMD_STEP, ENGINE_ONLY_STEP]) {
    clearEngineNotice(reportDir, step);
  }
}

/** The rows of the engine's report, without the files it could not parse. */
export function reportedRows(reportDir: string, report: unknown): Row[] {
  const unparsed = textsOf(fieldOf(report, 'syntaxErrorFiles'));
  return withoutContextMarks(
    reportDir,
    listOf(fieldOf(report, 'findings'))
      .map(engineFindingOf)
      .filter(({ file }) => !unparsed.includes(file)),
  );
}
