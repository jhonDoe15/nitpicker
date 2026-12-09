import { closeSync, mkdtempSync, openSync, rmSync, writeSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import type { Finding } from '../../../static-checks/shared.mts';
import type { QualityAreaOptions } from '../../typed/area-types.mts';
import { readLayout } from '../../../typed/head-policy.mts';
import { readHeadPolicyFile } from '../../../../../../shared/head-policy.mts';
import { customRuleFiles } from '../../../../../../shared/custom-rules/rule-files.mts';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import {
  type EngineFinding,
  readEngineFindings,
} from '../../../../../../shared/engine/engine-rows.mts';
import { runEngineSync } from '../../../../../../shared/engine/engine-run.mts';
import { fieldOf, textsOf } from '../../../../../../shared/values/readers.mts';
import { CUSTOM_PREFIX, customFindings } from './findings.mts';
import { listRules } from './rule-list.mts';

type EngineRun = {
  readonly binary: string;
  readonly rulesRoot: string;
  readonly sources: readonly string[];
  readonly ids: string;
};

function requiredEngine(options: QualityAreaOptions, sources: readonly string[]): string {
  const binary = findEngine(options.environment);
  if (binary === undefined) {
    const files = customRuleFiles(options.projectPolicyRoot, sources).join(', ');
    throw new Error(
      `nitpicker-engine is not available for ${process.platform}-${process.arch}, ` +
        `so these rule files did not run: ${files}`,
    );
  }
  return binary;
}

function writeFileList(list: string, root: string, files: readonly string[]): void {
  const descriptor = openSync(list, 'w');
  try {
    for (const file of files) {
      writeSync(descriptor, `${path.join(root, file)}\t${file}\n`);
    }
  } finally {
    closeSync(descriptor);
  }
}

function engineRows(
  options: QualityAreaOptions,
  files: readonly string[],
  run: EngineRun,
): EngineFinding[] {
  const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-custom-rules-'));
  try {
    const list = path.join(directory, 'files.tsv');
    const out = path.join(directory, 'findings.json');
    writeFileList(list, options.projectRoot, files);
    const custom = run.sources.flatMap((source) => [
      '--custom-rules',
      path.join(run.rulesRoot, source),
    ]);
    const result = runEngineSync(
      ['typescript-lint', '--files', list, ...custom, '--rules', run.ids, '--out', out],
      { binary: run.binary, cwd: options.projectRoot },
    );
    if (result.status !== 0) {
      throw new Error(`nitpicker-engine failed on the custom rules: ${result.stderr.trim()}`);
    }
    return readEngineFindings(out);
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
}

/**
 * Runs the project's own rule files (`.nitpicker/rules/` and `customRules`) on its code files in one engine pass.
 * The rules come from the head's policy root, so the base is measured with the same rules.
 */
export function runCustomRules(options: QualityAreaOptions): Finding[] {
  const sources = textsOf(
    fieldOf(fieldOf(readHeadPolicyFile(options.environment), 'customRules'), 'sources'),
  );
  if (sources.length === 0) {
    return [];
  }
  const rulesRoot = options.projectPolicyRoot;
  const binary = requiredEngine(options, sources);
  const rules = listRules(binary, rulesRoot, sources);
  const files = readLayout().projectCodeFiles(options.projectRoot);
  if (rules.length === 0 || files.length === 0) {
    return [];
  }
  const ids = rules.map(({ id }) => `${CUSTOM_PREFIX}${id}`).join(',');
  const rows = engineRows(options, files, { binary, rulesRoot, sources, ids });
  return customFindings(options.analyzerName, { root: options.projectRoot, rows, rules });
}
