import { mkdtempSync, rmSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../../../../../../shared/processes/run-folder/run-folder.mts';
import type { Finding } from '../../../static-checks/shared.mts';
import type { QualityAreaOptions } from '../../typed/area-types.mts';
import { readLayout } from '../../../../preset/head-policy.mts';
import { readHeadPolicyFile } from '../../../../../../shared/head-policy.mts';
import {
  customRuleFiles,
  missingFromSnapshot,
} from '../../../../../../shared/custom-rules/rule-files.mts';
import { isFile } from '../../../../../../shared/filesystem.mts';
import { configuredCompiler, nativeCompilerPath } from '../../../typed-engine/compiler-binary.mts';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { fieldOf, textsOf } from '../../../../../../shared/values/readers.mts';
import {
  customFindings,
  type CustomRuleFinding as RuleFinding,
} from '../../../../../../shared/custom-rules/findings.mts';
import type { RuleHeader } from '../../../../../../shared/custom-rules/rule-headers.mts';
import { listRules } from './rule-list.mts';
import { typescriptRows } from './engine-passes.mts';

const TYPESCRIPT_LANGUAGES = ['typescript', 'javascript'];
const JAVA = 'java';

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

/** The rule that notes `java` rules the run leaves out because the project disables the Java analyzer. */
export const JAVA_RULES_NOT_RUN_RULE = 'custom-rules/java-rules-not-run';

function javaNotes(
  analyzerName: string,
  rules: readonly RuleHeader[],
  facts: unknown,
): RuleFinding[] {
  const java = rules.filter(({ language }) => language === JAVA);
  if (java.length === 0 || fieldOf(facts, 'javaAnalyzer') === true) {
    return [];
  }
  return [
    {
      tool: analyzerName,
      rule: JAVA_RULES_NOT_RUN_RULE,
      path: '.',
      identity: JAVA_RULES_NOT_RUN_RULE,
      message:
        `The java custom rules (${java.map(({ id }) => id).join(', ')}) run in the java analyzer, ` +
        'with the build classpath, and this project disables it, so they did not run.',
      classification: 'descriptive',
    },
  ];
}

/**
 * Runs the project's own rule files (`.nitpicker/rules/` and `customRules`): checks every rule file and its
 * examples, and runs the `typescript` and `javascript` rules on the project's code files in one `typescript-lint`
 * pass. The `java` rules run in the Java analyzer's lint step, which has the build classpath. The rules come from
 * the head's policy root, so the base is measured with the same rules.
 */
export function runCustomRules(options: QualityAreaOptions): Finding[] {
  const facts = fieldOf(readHeadPolicyFile(options.environment), 'customRules');
  const sources = textsOf(fieldOf(facts, 'sources'));
  if (sources.length === 0) {
    return [];
  }
  const languages = textsOf(fieldOf(facts, 'languages'));
  const binary = requiredEngine(options, sources);
  checkSnapshot(options, sources);
  const { environment } = options;
  const compiler = nativeCompilerPath({ compiler: configuredCompiler(environment), environment });
  const rules = listRules({
    binary,
    root: options.projectPolicyRoot,
    sources,
    languages: languages.length === 0 ? TYPESCRIPT_LANGUAGES : languages,
    compiler,
  });
  return passFindings(options, {
    binary,
    sources,
    rules,
    facts,
    types: typesOf(options.projectRoot, compiler),
  });
}

function typesOf(
  projectRoot: string,
  compiler: string | undefined,
): { readonly compiler: string; readonly project: string } | undefined {
  const project = path.join(projectRoot, 'tsconfig.json');
  return compiler === undefined || !isFile(project) ? undefined : { compiler, project };
}

function passFindings(
  options: QualityAreaOptions,
  run: {
    readonly binary: string;
    readonly sources: readonly string[];
    readonly rules: readonly RuleHeader[];
    readonly facts: unknown;
    readonly types: { readonly compiler: string; readonly project: string } | undefined;
  },
): Finding[] {
  const { binary, sources, rules, facts, types } = run;
  const directory = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-custom-rules-'));
  try {
    const pass = {
      binary,
      projectRoot: options.projectRoot,
      directory,
      ruleSources: sources.map((source) => path.join(options.projectPolicyRoot, source)),
      rules: rules.filter(({ language }) => language !== JAVA),
      ...(types === undefined ? {} : { types }),
    };
    const rows = typescriptRows(pass, () => readLayout().projectCodeFiles(options.projectRoot));
    return [
      ...customFindings(options.analyzerName, { root: options.projectRoot, rows, rules }),
      ...javaNotes(options.analyzerName, rules, facts),
    ];
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
}
