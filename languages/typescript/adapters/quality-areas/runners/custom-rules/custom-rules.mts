import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import type { Finding } from '../../../static-checks/shared.mts';
import type { QualityAreaOptions } from '../../typed/area-types.mts';
import { readLayout } from '../../../typed/head-policy.mts';
import { readHeadPolicyFile } from '../../../../../../shared/head-policy.mts';
import { customRuleFiles } from '../../../../../../shared/custom-rules/rule-files.mts';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { readEngineFindings } from '../../../../../../shared/engine/engine-rows.mts';
import { runEngineSync } from '../../../../../../shared/engine/engine-run.mts';
import { fieldOf, textsOf } from '../../../../../../shared/values/readers.mts';
import { CUSTOM_PREFIX, customFindings } from './findings.mts';
import { listRules } from './rule-list.mts';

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
  const binary = findEngine(options.environment);
  if (binary === undefined) {
    const files = customRuleFiles(rulesRoot, sources).join(', ');
    throw new Error(
      `nitpicker-engine is not available for ${process.platform}-${process.arch}, ` +
        `so these rule files did not run: ${files}`,
    );
  }
  const rules = listRules(binary, rulesRoot, sources);
  const files = readLayout().projectCodeFiles(options.projectRoot);
  if (rules.length === 0 || files.length === 0) {
    return [];
  }
  const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-custom-rules-'));
  try {
    const list = path.join(directory, 'files.tsv');
    const out = path.join(directory, 'findings.json');
    writeFileSync(
      list,
      files.map((file) => `${path.join(options.projectRoot, file)}\t${file}\n`).join(''),
    );
    const ids = rules.map(({ id }) => `${CUSTOM_PREFIX}${id}`).join(',');
    const custom = sources.flatMap((source) => ['--custom-rules', path.join(rulesRoot, source)]);
    const run = runEngineSync(
      ['typescript-lint', '--files', list, ...custom, '--rules', ids, '--out', out],
      { binary, cwd: options.projectRoot },
    );
    if (run.status !== 0) {
      throw new Error(`nitpicker-engine failed on the custom rules: ${run.stderr.trim()}`);
    }
    const rows = readEngineFindings(out);
    return customFindings(options.analyzerName, { root: options.projectRoot, rows, rules });
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
}
