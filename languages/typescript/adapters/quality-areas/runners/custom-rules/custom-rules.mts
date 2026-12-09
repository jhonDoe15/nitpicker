import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import type { Finding } from '../../../static-checks/shared.mts';
import type { QualityAreaOptions } from '../../typed/area-types.mts';
import { readLayout } from '../../../typed/head-policy.mts';
import { readHeadPolicyFile } from '../../../../../../shared/head-policy.mts';
import {
  customRuleFiles,
  missingFromSnapshot,
} from '../../../../../../shared/custom-rules/rule-files.mts';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { fieldOf, textsOf } from '../../../../../../shared/values/readers.mts';
import { customFindings } from '../../../../../../shared/custom-rules/findings.mts';
import { listRules } from './rule-list.mts';
import { javaRows, typescriptRows, type Pass } from './engine-passes.mts';

const TYPESCRIPT_LANGUAGES = ['typescript', 'javascript'];

function checkSnapshot(options: QualityAreaOptions, sources: readonly string[]): void {
  const missing = missingFromSnapshot(options.liveProjectRoot, options.projectPolicyRoot, sources);
  if (missing.length > 0) {
    throw new Error(
      `these custom rule files are in the working tree but not in the snapshot being judged: ` +
        `${missing.join(', ')}. nitpicker reads rule files from the judged snapshot (the index ` +
        'with --staged); stage or commit them, or move them away.',
    );
  }
}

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

/**
 * Runs the project's own rule files (`.nitpicker/rules/` and `customRules`) on its code files: the `typescript`
 * and `javascript` rules in one `typescript-lint` pass, the `java` rules in one Java pass unless the Java analyzer
 * runs them in its build. The rules come from the head's policy root, so the base is measured with the same rules.
 */
export function runCustomRules(options: QualityAreaOptions): Finding[] {
  const facts = fieldOf(readHeadPolicyFile(options.environment), 'customRules');
  const sources = textsOf(fieldOf(facts, 'sources'));
  if (sources.length === 0) {
    return [];
  }
  const languages = textsOf(fieldOf(facts, 'languages'));
  const rulesRoot = options.projectPolicyRoot;
  const binary = requiredEngine(options, sources);
  checkSnapshot(options, sources);
  const rules = listRules({
    binary,
    root: rulesRoot,
    sources,
    languages: languages.length === 0 ? TYPESCRIPT_LANGUAGES : languages,
  });
  const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-custom-rules-'));
  try {
    function pass(java: boolean): Pass {
      return {
        binary,
        projectRoot: options.projectRoot,
        directory,
        ruleSources: sources.map((source) => path.join(rulesRoot, source)),
        rules: rules.filter(({ language }) => (language === 'java') === java),
      };
    }
    const rows = [
      ...typescriptRows(pass(false), () => readLayout().projectCodeFiles(options.projectRoot)),
      ...(fieldOf(facts, 'javaAnalyzer') === true ? [] : javaRows(pass(true))),
    ];
    return customFindings(options.analyzerName, { root: options.projectRoot, rows, rules });
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
}
