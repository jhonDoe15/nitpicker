import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../../../../shared/processes/run-folder/run-folder.mts';
import { ruleHeaders } from '../../../../shared/custom-rules/rule-headers.mts';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { fieldOf, textsOf } from '../../../../shared/values/readers.mts';
import {
  JAVA_CUSTOM_RULES_VARIABLE,
  type JavaCustomRules,
} from '../../builds/custom-rules/custom-rules-engine.mts';

type Environment = Readonly<Record<string, string | undefined>>;

const JAVA = 'java';

type Roots = { readonly projectRoot: string; readonly rulesRoot: string };

function javaRules(
  headPolicy: unknown,
  { projectRoot, rulesRoot }: Roots,
  binary: string,
): JavaCustomRules {
  const sources = textsOf(fieldOf(fieldOf(headPolicy, 'customRules'), 'sources')).map((source) =>
    path.join(rulesRoot, source),
  );
  try {
    const rules = ruleHeaders({ binary, root: rulesRoot, sources });
    return { root: projectRoot, sources, rules: rules.filter(({ language }) => language === JAVA) };
  } catch {
    return { root: projectRoot, sources, rules: [] };
  }
}

/**
 * Runs `analyze` with an environment that hands the project's `java` custom rules to the build's lint step, when
 * the head policy gives them to the Java analyzer. Rule files with problems are left out: the `custom-rules`
 * analyzer reports those problems.
 */
export function withJavaCustomRules<Result>(
  {
    headPolicy,
    projectRoot,
    rulesRoot,
    environment,
  }: {
    readonly headPolicy: unknown;
    readonly projectRoot: string;
    readonly rulesRoot: string;
    readonly environment: Environment;
  },
  analyze: (environment: Environment) => Result,
): Result {
  const binary = findEngine(environment);
  if (
    fieldOf(fieldOf(headPolicy, 'customRules'), 'javaAnalyzer') !== true ||
    binary === undefined
  ) {
    return analyze(environment);
  }
  const custom = javaRules(headPolicy, { projectRoot, rulesRoot }, binary);
  if (custom.rules.length === 0) {
    return analyze(environment);
  }
  const directory = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-java-custom-rules-'));
  try {
    const listed = path.join(directory, 'rules.json');
    writeFileSync(listed, JSON.stringify(custom));
    return analyze({ ...environment, [JAVA_CUSTOM_RULES_VARIABLE]: listed });
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
}
