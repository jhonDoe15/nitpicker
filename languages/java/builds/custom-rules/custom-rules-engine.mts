import { readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { CUSTOM_PREFIX } from '../../../../shared/custom-rules/findings.mts';
import { ruleHeaderOf, type RuleHeader } from '../../../../shared/custom-rules/rule-headers.mts';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import type {
  EngineEnvironment,
  EngineRun,
  EngineStart,
} from '../../../../shared/engine/engine-run.mts';
import { runSteps, type EngineSteps } from '../../../../shared/engine/module/engine-steps.mts';
import { fieldOf, listOf, parseJson, textOf, textsOf } from '../../../../shared/values/readers.mts';

/** Names the file that lists the project's `java` custom rules for the build's lint step. */
export const JAVA_CUSTOM_RULES_VARIABLE = 'NITPICKER_JAVA_CUSTOM_RULES';
/** What the lint step ran: the rules, and why the engine failed when it did. */
export const CUSTOM_RULES_RUN = 'custom-rules-run.json';
/** The engine's Java report of the custom rules. */
export const CUSTOM_RULES_REPORT = 'custom-rules-report.json';

export type JavaCustomRules = {
  /** The project root: the engine matches the rules' `files` globs on paths relative to it. */
  readonly root: string;
  /** The rule files and folders, as absolute paths. */
  readonly sources: readonly string[];
  readonly rules: readonly RuleHeader[];
};

export type CustomRulesPlan = {
  readonly reportDir: string;
  /** The module's hand-written source folders, as the PMD pass reads them. */
  readonly sources: readonly string[];
  /** The file that lists the module's compile classpath and classes. */
  readonly auxClasspath: string;
  readonly javaHome: string;
};

function javaCustomRulesOf(file: string): JavaCustomRules {
  const value = parseJson(readFileSync(file, 'utf8'));
  return {
    root: textOf(fieldOf(value, 'root')),
    sources: textsOf(fieldOf(value, 'sources')),
    rules: listOf(fieldOf(value, 'rules')).map(ruleHeaderOf),
  };
}

function engineArguments(plan: CustomRulesPlan, custom: JavaCustomRules): string[] {
  return [
    'java',
    ...plan.sources,
    ...custom.sources.flatMap((source) => ['--custom-rules', source]),
    ...['--custom-rules-root', custom.root],
    ...['--rules', custom.rules.map(({ id }) => `${CUSTOM_PREFIX}${id}`).join(',')],
    ...['--classpath', plan.auxClasspath, '--jdk', plan.javaHome],
    ...['--out', path.join(plan.reportDir, CUSTOM_RULES_REPORT)],
  ];
}

type EngineInputs = { readonly binary: string; readonly custom: JavaCustomRules };

function engineInputsOf(
  plan: CustomRulesPlan,
  environment: EngineEnvironment,
): EngineInputs | undefined {
  const listed = environment[JAVA_CUSTOM_RULES_VARIABLE];
  const binary = findEngine(environment);
  if (listed === undefined || listed === '' || binary === undefined || plan.sources.length === 0) {
    return undefined;
  }
  const custom = javaCustomRulesOf(listed);
  return custom.rules.length === 0 ? undefined : { binary, custom };
}

function failureOf({ status, stderr }: EngineRun): { readonly failure?: string } {
  return status === 0 ? {} : { failure: stderr.trim() || `exit status ${String(status)}` };
}

/**
 * The engine call that runs the project's `java` custom rules on the module's sources with the module's classpath,
 * so `type` and `subtypeOf` see library types, as steps: it writes what ran next to the engine's report for the
 * Java analyzer to read.
 */
export function* customRulesSteps(
  plan: CustomRulesPlan,
  environment: EngineEnvironment,
): EngineSteps<void> {
  for (const name of [CUSTOM_RULES_RUN, CUSTOM_RULES_REPORT]) {
    rmSync(path.join(plan.reportDir, name), { force: true });
  }
  const inputs = engineInputsOf(plan, environment);
  if (inputs === undefined) {
    return;
  }
  const { binary, custom } = inputs;
  const result = yield { argumentList: engineArguments(plan, custom), binary, environment };
  writeFileSync(
    path.join(plan.reportDir, CUSTOM_RULES_RUN),
    JSON.stringify({ rules: custom.rules, ...failureOf(result) }),
  );
}

/** Runs `customRulesSteps` on its own. */
export function customRulesOnEngine(
  plan: CustomRulesPlan,
  environment: EngineEnvironment,
  run?: EngineStart,
): void {
  runSteps(customRulesSteps(plan, environment), run);
}
