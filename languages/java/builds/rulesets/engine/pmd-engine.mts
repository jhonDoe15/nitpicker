import { readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import {
  clearEngineNotice,
  engineReasonOf,
  noticeFor,
  writeEngineNotice,
} from '../../../../../shared/engine/notices/engine-notices.mts';
import {
  writtenFile,
  type EngineEnvironment as Environment,
  type EngineHooks,
  type EngineLog,
} from '../../../../../shared/engine/engine-run.mts';
import {
  runSteps,
  type EngineStep,
  type EngineSteps,
} from '../../../../../shared/engine/module/engine-steps.mts';
import {
  engineFindingOf,
  type EngineFinding as Row,
} from '../../../../../shared/engine/engine-rows.mts';
import {
  fieldOf,
  listOf,
  messageOf,
  parseJson,
  textOf,
  textsOf,
} from '../../../../../shared/values/readers.mts';
import { covers, crashLog, isCrashed, onlyFiles, renderedRuleset, sarifOf } from './pmd-render.mts';
import { engineRule, type EngineRule, ruleLevel } from './pmd-rule-parts.mts';
import {
  ENGINE_FALLBACK,
  fellBack,
  handBackReason,
  projectStop,
  spawnedLoadCheck,
  unavailableReason,
  stopBeforeEngine,
  type LoadCheck,
} from './pmd-fallback.mts';
import { engineSplits, type Split } from './pmd-splits.mts';
import { pmdSafeRulesets } from './safe/pmd-safe.mts';
import { javaReport } from '../../../../../shared/engine/report/engine-report.mts';
import { CONTEXT_MARKS, contextMarkRules, withoutContextMarks } from './marks/context-marks.mts';

export type PmdEnginePlan = {
  readonly reportDir: string;
  readonly rulesets: readonly string[];
  /** The rulesets that hold the project's own rules. */
  readonly project: readonly string[];
  /** Nitpicker rules the project overrides inside the test and main layers. */
  readonly overlaid: readonly string[];
  readonly pmdClasspath: readonly string[];
  readonly sources: readonly string[];
  readonly auxClasspath: string;
  readonly pmdJar: string;
  readonly javaHome: string;
  readonly suppressMarker: string;
  /**
   * The module's main source folders. When there are any, the same engine call runs
   * `MAIN_SOURCE_RULES`, engine rules PMD has no counterpart of, over the main files only; their
   * rows print as PMD rows.
   */
  readonly mainSources?: readonly string[];
};
export type PmdEngineHooks = EngineHooks & { readonly loadCheck?: LoadCheck };
export const ENGINE_SARIF = 'pmd-engine.sarif';
export const ENGINE_LOG = 'pmd-engine-log.txt';
const ENGINE_RULES = 'pmd-engine-rules.json';
const ENGINE_REPORT = 'pmd-engine-report.json';
const XPATH_RULE_KIND = '_XPath';
/** Engine-only rules about main code; one reads every main file of a module before it reports. */
export const MAIN_SOURCE_RULES = [
  'ThreadLocalNeverRemoved',
  'BypassedCollaborator',
  'HttpClientWithoutBootBuilder',
  'SelfBuiltClient',
  'HandBuiltBean',
  'SpringSecurityShadowedMatcher',
];
/** Reads the test sources against the classes of the run, which the engine call holds together. */
export const PRIVATE_REFLECTION_RULE = 'ReflectionOnPrivateMemberInTest';

export function enginePlanOf(
  plan: unknown,
  reportDir: string,
  guards: readonly string[],
): PmdEnginePlan | undefined {
  if (plan === undefined) {
    return undefined;
  }
  return {
    reportDir,
    rulesets: [...textsOf(fieldOf(plan, 'rulesets')), ...guards],
    project: textsOf(fieldOf(plan, 'project')),
    overlaid: textsOf(fieldOf(plan, 'overlaid')),
    pmdClasspath: textsOf(fieldOf(plan, 'pmdClasspath')),
    sources: textsOf(fieldOf(plan, 'sources')),
    auxClasspath: textOf(fieldOf(plan, 'auxClasspath')),
    pmdJar: textOf(fieldOf(plan, 'pmdJar')),
    javaHome: textOf(fieldOf(plan, 'javaHome')),
    suppressMarker: textOf(fieldOf(plan, 'suppressMarker')),
    mainSources: textsOf(fieldOf(plan, 'mainSources')),
  };
}

function engineRuleArguments({ mainSources = [] }: PmdEnginePlan): string[] {
  const always = [XPATH_RULE_KIND, PRIVATE_REFLECTION_RULE];
  return mainSources.length === 0
    ? ['--rules', always.join(',')]
    : [
        ...['--rules', [...always, ...MAIN_SOURCE_RULES].join(',')],
        ...['--main-roots', mainSources.join(path.delimiter)],
      ];
}

function pmdRulesets(
  { reportDir, rulesets }: PmdEnginePlan,
  splits: ReadonlyMap<string, Split>,
  unparsed: readonly string[],
): string[] {
  return rulesets.flatMap((file, index) => {
    const split = splits.get(file);
    if (split === undefined) {
      return [file];
    }
    const base = `pmd-${String(index)}`;
    const again = unparsed.filter((source) => covers(split, source));
    return [
      ...(split.onPmd.length === 0
        ? []
        : [
            writtenFile(
              path.join(reportDir, `${base}-coded.xml`),
              renderedRuleset(split.name, split, split.onPmd),
            ),
          ]),
      ...(again.length === 0 || split.onEngine.length === 0
        ? []
        : [
            writtenFile(
              path.join(reportDir, `${base}-unparsed.xml`),
              renderedRuleset(`${split.name}-unparsed`, onlyFiles(again), split.onEngine),
            ),
          ]),
    ];
  });
}

const PMD_STEP = {
  step: 'pmd',
  tool: 'pmd',
  label: 'PMD',
  unchecked: "nitpicker's PMD rules that run on the engine",
};

function* engineRun(
  plan: PmdEnginePlan,
  rules: readonly EngineRule[],
  call: EngineStep,
): EngineSteps<unknown> {
  writeFileSync(path.join(plan.reportDir, ENGINE_RULES), JSON.stringify(rules));
  const { status, stderr } = yield call;
  if (status !== 0) {
    throw new Error(stderr.trim() === '' ? `exit status ${String(status)}` : stderr.trim());
  }
  return javaReport(parseJson(readFileSync(path.join(plan.reportDir, ENGINE_REPORT), 'utf8')));
}

function notChecked(
  plan: PmdEnginePlan,
  splits: ReadonlyMap<string, Split>,
  { reason, failed }: { readonly reason: string; readonly failed: boolean },
): string[] {
  withoutEngineReports(plan.reportDir);
  writeEngineNotice(plan.reportDir, noticeFor(PMD_STEP, reason, failed));
  const ours = new Map([...splits].filter(([file]) => !plan.project.includes(file)));
  return pmdRulesets(plan, ours, []);
}

function engineArguments(plan: PmdEnginePlan): string[] {
  return [
    'java',
    ...plan.sources,
    ...engineRuleArguments(plan),
    ...['--classpath', plan.auxClasspath],
    ...['--xpath-rules', path.join(plan.reportDir, ENGINE_RULES)],
    ...['--suppress-marker', plan.suppressMarker, '--jdk', plan.javaHome],
    ...['--out', path.join(plan.reportDir, ENGINE_REPORT)],
  ];
}

function writeEngineReports(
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

export function withoutEngineReports(reportDir: string): void {
  for (const name of [ENGINE_SARIF, ENGINE_LOG, ENGINE_REPORT, ENGINE_FALLBACK, CONTEXT_MARKS]) {
    rmSync(path.join(reportDir, name), { force: true });
  }
  clearEngineNotice(reportDir, PMD_STEP.step);
}

type EngineReport = {
  readonly plan: PmdEnginePlan;
  readonly splits: ReadonlyMap<string, Split>;
  readonly report: unknown;
  readonly log: EngineLog | undefined;
};

function withEngineReport({ plan, splits, report, log }: EngineReport): string[] {
  const unparsed = textsOf(fieldOf(report, 'syntaxErrorFiles'));
  const all = withoutContextMarks(
    plan.reportDir,
    listOf(fieldOf(report, 'findings'))
      .map(engineFindingOf)
      .filter(({ file }) => !unparsed.includes(file)),
  );
  const handedBack = handBackReason(all);
  if (handedBack !== undefined) {
    withoutEngineReports(plan.reportDir);
    return fellBack(plan, log, [handedBack]);
  }
  const forPmd = pmdRulesets(plan, splits, unparsed);
  writeEngineReports(plan.reportDir, all, splits);
  return forPmd;
}

function* rulesetsAfterEngine(
  plan: PmdEnginePlan,
  environment: Environment,
  { log, loadCheck = spawnedLoadCheck }: PmdEngineHooks,
): EngineSteps<string[]> {
  const found = engineSplits(plan);
  const rules = [...found.splits.values()].flatMap((split) =>
    split.onEngine.map((rule) => engineRule(rule, split, split.vouched.has(rule.name))),
  );
  const binary = findEngine(environment);
  const unavailable = rules.length === 0 ? undefined : unavailableReason(plan, binary);
  if (unavailable !== undefined) {
    return projectStop(plan, found) === undefined
      ? notChecked(plan, found.splits, { reason: unavailable, failed: false })
      : fellBack(plan, log, []);
  }
  const stop = stopBeforeEngine({ plan, found, rules, loadCheck });
  if (stop !== undefined) {
    return fellBack(plan, log, stop);
  }
  let report: unknown;
  try {
    report = yield* engineRun(plan, [...rules, ...contextMarkRules()], {
      argumentList: engineArguments(plan),
      binary: textOf(binary),
      environment,
    });
  } catch (error) {
    return notChecked(plan, found.splits, { reason: engineReasonOf(error), failed: true });
  }
  return withEngineReport({ plan, splits: found.splits, report, log });
}

export function* pmdSteps(
  plan: PmdEnginePlan,
  environment: Environment,
  hooks: PmdEngineHooks = {},
): EngineSteps<string[]> {
  withoutEngineReports(plan.reportDir);
  try {
    return pmdSafeRulesets(yield* rulesetsAfterEngine(plan, environment, hooks), plan.reportDir);
  } catch (error) {
    withoutEngineReports(plan.reportDir);
    return pmdSafeRulesets(fellBack(plan, hooks.log, [messageOf(error)]), plan.reportDir);
  }
}

export function pmdRulesetsWithEngine(
  plan: PmdEnginePlan,
  environment: Environment,
  hooks: PmdEngineHooks = {},
): string[] {
  return runSteps(pmdSteps(plan, environment, hooks), hooks.run);
}
