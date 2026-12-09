import { readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { engineReadsJdk, findEngine } from '../../../../shared/engine/engine-binary.mts';
import { TOOL_RUN_CEILING_MS } from '../../../../shared/processes/deadlines.mts';
import {
  runEngineSync,
  startEngine,
  writtenFile,
  type EngineEnvironment as Environment,
  type EngineHandle,
  type EngineHooks,
  type EngineLaunch,
} from '../../../../shared/engine/engine-run.mts';
import { fieldOf, messageOf, parseJson, textsOf } from '../../../../shared/values/readers.mts';
import { engineSarif } from './results/spotbugs-engine-sarif.mts';
import { withoutLombokWrites } from './spotbugs-lombok.mts';
import { visibleArguments } from './detectors/spotbugs-visible.mts';
import {
  lombokVersionIn,
  type ProcessorPlan,
  spotbugsWholeReason,
} from './processors/spotbugs-processors.mts';
import { processorArguments, rewrittenOf } from '../errorprone/processors/processor-sources.mts';
import { levelArguments, levelOf } from './processors/spotbugs-level.mts';
import { entriesRunProcessors } from './processors/processor-entries.mts';
import {
  contextArguments,
  contextRootsOf,
  listedSources,
  reportedSources,
  type GeneratedPlan,
} from './processors/spotbugs-generated.mts';
import { EXCLUDE_FILE, spotbugsArgumentsFor } from './detectors/spotbugs-detectors.mts';
import { spotbugsArgumentsLeft, spotbugsLeft } from './detectors/spotbugs-plan.mts';
import { ON_ENGINE } from './spotbugs-patterns.mts';
import { javaReport } from '../../../../shared/engine/report/engine-report.mts';

export { ON_ENGINE } from './spotbugs-patterns.mts';

type EngineInputs = ProcessorPlan & GeneratedPlan;

export type SpotbugsEnginePlan = EngineInputs & {
  readonly reportDir: string;
  readonly classpath: readonly string[];
  readonly auxiliary?: readonly string[];
  readonly release?: string;
  readonly source?: string;
  readonly javaHome: string;
};

export const SPOTBUGS_ENGINE_SARIF = 'spotbugs-engine.sarif';
export const SPOTBUGS_ENGINE_ARGUMENTS = 'spotbugs-engine-arguments.txt';
const SOURCES_FILE = 'spotbugs-engine-sources.txt';
const CLASSPATH_FILE = 'spotbugs-engine-classpath.txt';
const CLASSES_FILE = 'spotbugs-engine-classes.txt';
const REPORT_FILE = 'spotbugs-engine-report.json';
const RUN_FILE = 'spotbugs-engine-run.json';
const RUN_SETTINGS = JSON.stringify({ 'spotbugs-only': ON_ENGINE.join(',') });

export function spotbugsPlanOf(plan: unknown): SpotbugsEnginePlan {
  const auxiliary = fieldOf(plan, 'auxiliary');
  const processorPath = textsOf(fieldOf(plan, 'processorPath'));
  return {
    reportDir: String(fieldOf(plan, 'reportDir')),
    sources: textsOf(fieldOf(plan, 'sources')),
    classpath: textsOf(fieldOf(plan, 'classpath')),
    ...(Array.isArray(auxiliary) ? { auxiliary: textsOf(auxiliary) } : {}),
    classes: textsOf(fieldOf(plan, 'classes')),
    processorPath,
    runsProcessors: entriesRunProcessors(processorPath),
    projectArguments: textsOf(fieldOf(plan, 'projectArguments')),
    processorOutputs: textsOf(fieldOf(plan, 'processorOutputs')),
    generatedRoots: textsOf(fieldOf(plan, 'generatedRoots')),
    analyzeGenerated: fieldOf(plan, 'analyzeGenerated') === true,
    ...levelOf(plan),
    javaHome: String(fieldOf(plan, 'javaHome')),
  };
}

function inputArguments(plan: SpotbugsEnginePlan, lombok: boolean): string[] {
  const sources = writtenFile(
    path.join(plan.reportDir, SOURCES_FILE),
    listedSources(plan)
      .map((file) => `${file}\n`)
      .join(''),
  );
  const lookup = writtenFile(path.join(plan.reportDir, CLASSPATH_FILE), plan.classpath.join('\n'));
  const classes = plan.classes ?? [];
  const compiled =
    lombok && classes.length > 0
      ? ['--classes', writtenFile(path.join(plan.reportDir, CLASSES_FILE), classes.join('\n'))]
      : [];
  return [
    '--files',
    sources,
    '--rules',
    '_SpotBugs',
    '--classpath',
    lookup,
    ...visibleArguments(plan.reportDir, plan.auxiliary),
    ...(lombok ? ['--lombok'] : []),
    ...compiled,
    ...levelArguments(plan),
  ];
}

function collected(wait: EngineHandle, report: string): unknown {
  const { status, stderr } = wait();
  if (status !== 0) {
    throw new Error(stderr.trim());
  }
  const parsed = javaReport(parseJson(readFileSync(report, 'utf8')));
  const [unparsed] = textsOf(fieldOf(parsed, 'syntaxErrorFiles'));
  if (unparsed !== undefined) {
    throw new Error(`it could not read ${unparsed}`);
  }
  const [rewritten] = rewrittenOf(parsed);
  if (rewritten !== undefined) {
    throw new Error(`a class file does not match its source (${rewritten})`);
  }
  return parsed;
}

function startReport(
  plan: SpotbugsEnginePlan,
  lombok: boolean,
  {
    binary,
    environment,
    launch,
  }: { binary: string; environment: Environment; launch: EngineLaunch },
): () => unknown {
  const report = path.join(plan.reportDir, REPORT_FILE);
  rmSync(report, { force: true });
  const settings = [
    ...contextArguments(plan),
    ...processorArguments('spotbugs', {
      runs: plan.runsProcessors,
      lombok,
      ownClasses: plan.classes ?? [],
      contextRoots: contextRootsOf(plan),
    }),
    ...['--jdk', plan.javaHome],
    ...['--run', writtenFile(path.join(plan.reportDir, RUN_FILE), RUN_SETTINGS)],
  ];
  const wait = launch([...inputArguments(plan, lombok), ...settings, '--out', report], {
    binary,
    environment,
  });
  return () => collected(wait, report);
}

function usable(plan: SpotbugsEnginePlan, binary: string | undefined): binary is string {
  return binary !== undefined && reportedSources(plan).length > 0 && engineReadsJdk(plan.javaHome);
}

export function withoutSpotbugsEngineReport(reportDir: string): void {
  for (const name of [SPOTBUGS_ENGINE_SARIF, EXCLUDE_FILE, SPOTBUGS_ENGINE_ARGUMENTS]) {
    rmSync(path.join(reportDir, name), { force: true });
  }
}

function enginePatterns(plan: SpotbugsEnginePlan, lombok: boolean): readonly string[] {
  const classes = (plan.classes ?? []).length > 0 ? 'compiled' : 'uncompiled';
  return lombok ? withoutLombokWrites(ON_ENGINE, classes) : ON_ENGINE;
}

type Prepared = {
  readonly binary: string;
  readonly lombok: boolean;
  readonly patterns: readonly string[];
};

function preparedFor(
  plan: SpotbugsEnginePlan,
  environment: Environment,
  log: EngineHooks['log'],
): Prepared | undefined {
  withoutSpotbugsEngineReport(plan.reportDir);
  const binary = findEngine(environment);
  if (!usable(plan, binary)) {
    return undefined;
  }
  const reason = spotbugsWholeReason(plan);
  if (reason !== undefined) {
    log?.write(
      `nitpicker: the engine does not run its SpotBugs patterns, SpotBugs runs them: ${reason}\n`,
    );
    return undefined;
  }
  const lombok = lombokVersionIn(plan) !== undefined;
  return { binary, lombok, patterns: enginePatterns(plan, lombok) };
}

function launchOf({ run }: EngineHooks, concurrent: boolean): EngineLaunch {
  if (concurrent && run === undefined) {
    return (argumentList, options) =>
      startEngine(argumentList, { ...options, timeoutMs: TOOL_RUN_CEILING_MS });
  }
  const start = run ?? ((argumentList, options) => runEngineSync(argumentList, options));
  return (argumentList, options) => {
    const result = start(argumentList, options);
    return () => result;
  };
}

function failed(plan: SpotbugsEnginePlan, error: unknown, log: EngineHooks['log']): string[] {
  const reason = messageOf(error);
  log?.write(
    `nitpicker: the engine did not run its SpotBugs patterns, SpotBugs runs them: ${reason}\n`,
  );
  withoutSpotbugsEngineReport(plan.reportDir);
  return [];
}

function reported(
  plan: SpotbugsEnginePlan,
  { patterns, collect }: { patterns: readonly string[]; collect: () => unknown },
  log: EngineHooks['log'],
): boolean {
  try {
    writeFileSync(
      path.join(plan.reportDir, SPOTBUGS_ENGINE_SARIF),
      engineSarif(collect(), { patterns, contextRoots: contextRootsOf(plan) }),
    );
    return true;
  } catch (error) {
    failed(plan, error, log);
    return false;
  }
}

export function spotbugsOnEngine(
  plan: SpotbugsEnginePlan,
  environment: Environment,
  hooks: EngineHooks = {},
): string[] {
  const prepared = preparedFor(plan, environment, hooks.log);
  if (prepared === undefined) {
    return [];
  }
  const { binary, lombok, patterns } = prepared;
  try {
    const collect = startReport(plan, lombok, {
      binary,
      environment,
      launch: launchOf(hooks, false),
    });
    return reported(plan, { patterns, collect }, hooks.log)
      ? spotbugsArgumentsLeft(plan.reportDir, patterns, environment)
      : [];
  } catch (error) {
    return failed(plan, error, hooks.log);
  }
}

/**
 * The engine's SpotBugs patterns running next to SpotBugs. `arguments` are the ones the sequential
 * run would give SpotBugs (omitted detectors and an exclude filter), so it can start at once;
 * `finish` waits for the engine and returns false when it failed, so SpotBugs has to run again
 * without them. When `alone` is true nothing is left for SpotBugs: the
 * caller starts it only if `finish` returns false, with no added arguments.
 */
export type SpotbugsEngineStart = {
  readonly arguments: readonly string[];
  readonly alone: boolean;
  finish(): boolean;
};

export function startSpotbugsOnEngine(
  plan: SpotbugsEnginePlan,
  environment: Environment,
  hooks: EngineHooks = {},
): SpotbugsEngineStart | undefined {
  const prepared = preparedFor(plan, environment, hooks.log);
  if (prepared === undefined) {
    return undefined;
  }
  const { binary, lombok, patterns } = prepared;
  const added = spotbugsArgumentsFor(plan.reportDir, patterns);
  try {
    const collect = startReport(plan, lombok, {
      binary,
      environment,
      launch: launchOf(hooks, true),
    });
    return {
      arguments: added,
      alone: !spotbugsLeft(patterns, environment),
      finish: () => reported(plan, { patterns, collect }, hooks.log),
    };
  } catch (error) {
    failed(plan, error, hooks.log);
    return undefined;
  }
}
