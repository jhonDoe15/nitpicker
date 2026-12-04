import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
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
import {
  fieldOf,
  listOf,
  messageOf,
  optionalText,
  parseJson,
  textsOf,
} from '../../../../shared/values/readers.mts';
import { engineSpotbugsFindingOf, spotbugsResultOf } from './results/spotbugs-results.mts';
import {
  type ProcessorKind,
  lombokMarksGenerated,
  processorKind,
  withoutLombokWrites,
} from './spotbugs-lombok.mts';
import { lombokVersionOf, marksGeneratedByDefault } from './spotbugs-lombok-version.mts';
import { EXCLUDE_FILE, writtenExclude } from './detectors/spotbugs-detectors.mts';
import { spotbugsArgumentsLeft, spotbugsLeft } from './detectors/spotbugs-plan.mts';
import { ON_ENGINE } from './spotbugs-patterns.mts';

export { ON_ENGINE } from './spotbugs-patterns.mts';

export type SpotbugsEnginePlan = {
  readonly reportDir: string;
  readonly sources: readonly string[];
  readonly classpath: readonly string[];
  readonly classes?: readonly string[];
  readonly processorPath: readonly string[];
  readonly processors?: ProcessorKind;
  readonly lombokVersion?: string;
  /** The module's `--release`, else its `-source`: javac compiles concatenation by release. */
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

export function spotbugsPlanOf(plan: unknown): SpotbugsEnginePlan {
  return {
    reportDir: String(fieldOf(plan, 'reportDir')),
    sources: textsOf(fieldOf(plan, 'sources')),
    classpath: textsOf(fieldOf(plan, 'classpath')),
    classes: textsOf(fieldOf(plan, 'classes')),
    processorPath: textsOf(fieldOf(plan, 'processorPath')),
    ...levelOf(plan),
    javaHome: String(fieldOf(plan, 'javaHome')),
  };
}

function levelOf(plan: unknown): Pick<SpotbugsEnginePlan, 'release' | 'source'> {
  const release = optionalText(fieldOf(plan, 'release'));
  const source = optionalText(fieldOf(plan, 'source'));
  return {
    ...(release === undefined ? {} : { release }),
    ...(source === undefined ? {} : { source }),
  };
}

function levelArguments(plan: SpotbugsEnginePlan): string[] {
  if (plan.release !== undefined && /^\d+$/u.test(plan.release)) {
    return ['--release', plan.release];
  }
  return plan.source === undefined ? [] : ['--source', plan.source];
}

function inputArguments(plan: SpotbugsEnginePlan, lombok: boolean): string[] {
  const sources = writtenFile(
    path.join(plan.reportDir, SOURCES_FILE),
    plan.sources.map((file) => `${file}\n`).join(''),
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
  const parsed = parseJson(readFileSync(report, 'utf8'));
  const [unparsed] = textsOf(fieldOf(parsed, 'syntaxErrorFiles'));
  if (unparsed !== undefined) {
    throw new Error(`it could not read ${unparsed}`);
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
  const wait = launch([...inputArguments(plan, lombok), '--out', report], {
    binary,
    environment: {
      ...environment,
      NP_SB_ONLY: ON_ENGINE.join(','),
      NITPICKER_JDK: plan.javaHome,
    },
  });
  return () => collected(wait, report);
}

function engineSarif(report: unknown, patterns: readonly string[]): string {
  const results = listOf(fieldOf(report, 'findings'))
    .map(engineSpotbugsFindingOf)
    .filter(({ rule }) => patterns.includes(rule))
    .map(spotbugsResultOf);
  return JSON.stringify({
    version: '2.1.0',
    runs: [{ tool: { driver: { name: 'SpotBugs', rules: [] } }, results }],
  });
}

function usable(plan: SpotbugsEnginePlan, binary: string | undefined): binary is string {
  return (
    binary !== undefined && plan.sources.length > 0 && existsSync(path.join(plan.javaHome, 'jmods'))
  );
}

function marked(plan: SpotbugsEnginePlan): boolean {
  const version = plan.lombokVersion ?? lombokVersionOf(plan.processorPath);
  return lombokMarksGenerated(plan.sources, marksGeneratedByDefault(version));
}

function processorsOn(plan: SpotbugsEnginePlan): ProcessorKind {
  const processors = plan.processors ?? processorKind(plan.processorPath);
  return processors === 'lombok' && !marked(plan) ? 'other' : processors;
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

function preparedFor(plan: SpotbugsEnginePlan, environment: Environment): Prepared | undefined {
  withoutSpotbugsEngineReport(plan.reportDir);
  const binary = findEngine(environment);
  const processors = processorsOn(plan);
  if (!usable(plan, binary) || processors === 'other') {
    return undefined;
  }
  const lombok = processors === 'lombok';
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
      engineSarif(collect(), patterns),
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
  const prepared = preparedFor(plan, environment);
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
 * The engine's SpotBugs patterns running next to SpotBugs. `arguments` filter them out of SpotBugs'
 * report from the start; `finish` waits for the engine and returns false when it failed, so
 * SpotBugs has to run again without them. When `alone` is true nothing is left for SpotBugs: the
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
  const prepared = preparedFor(plan, environment);
  if (prepared === undefined) {
    return undefined;
  }
  const { binary, lombok, patterns } = prepared;
  const exclude = writtenExclude(plan.reportDir, patterns);
  try {
    const collect = startReport(plan, lombok, {
      binary,
      environment,
      launch: launchOf(hooks, true),
    });
    return {
      arguments: ['-exclude', exclude],
      alone: !spotbugsLeft(patterns, environment),
      finish: () => reported(plan, { patterns, collect }, hooks.log),
    };
  } catch (error) {
    failed(plan, error, hooks.log);
    return undefined;
  }
}
