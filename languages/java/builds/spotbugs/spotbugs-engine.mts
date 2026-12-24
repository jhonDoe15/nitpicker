import { readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import {
  engineLaunch,
  writtenFile,
  type EngineEnvironment as Environment,
  type EngineHandle,
  type EngineHooks,
  type EngineLaunch,
} from '../../../../shared/engine/engine-run.mts';
import { buildCallLaunch } from '../../../../shared/engine/module/module-launch.mts';
import { fieldOf, parseJson, textsOf } from '../../../../shared/values/readers.mts';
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
import { spotbugsArgumentsFor, spotbugsDroppedArguments } from './detectors/spotbugs-detectors.mts';
import { spotbugsArgumentsLeft, spotbugsLeft } from './detectors/spotbugs-plan.mts';
import { ON_ENGINE } from './spotbugs-patterns.mts';
import { javaReport } from '../../../../shared/engine/report/engine-report.mts';
import {
  failed,
  handedBack,
  leftToSpotbugs,
  notChecked,
  SPOTBUGS_ENGINE_SARIF,
  unavailableReason,
  withoutSpotbugsEngineReport,
} from './results/spotbugs-engine-notice.mts';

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

export {
  SPOTBUGS_ENGINE_ARGUMENTS,
  SPOTBUGS_ENGINE_SARIF,
  SPOTBUGS_HAND_BACK_ARGUMENTS,
  withoutSpotbugsEngineReport,
} from './results/spotbugs-engine-notice.mts';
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

class HandBackError extends Error {}

function collected(wait: EngineHandle, report: string): unknown {
  const { status, stderr } = wait();
  if (status !== 0) {
    throw new Error(stderr.trim());
  }
  const parsed = javaReport(parseJson(readFileSync(report, 'utf8')));
  const [unparsed] = textsOf(fieldOf(parsed, 'syntaxErrorFiles'));
  if (unparsed !== undefined) {
    throw new HandBackError(`it could not read ${unparsed}`);
  }
  const [rewritten] = rewrittenOf(parsed);
  if (rewritten !== undefined) {
    throw new HandBackError(`a class file does not match its source (${rewritten})`);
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

function enginePatterns(plan: SpotbugsEnginePlan, lombok: boolean): readonly string[] {
  const classes = (plan.classes ?? []).length > 0 ? 'compiled' : 'uncompiled';
  return lombok ? withoutLombokWrites(ON_ENGINE, classes) : ON_ENGINE;
}

type Prepared = {
  readonly binary: string | undefined;
  readonly lombok: boolean;
  readonly patterns: readonly string[];
};

function preparedFor(
  plan: SpotbugsEnginePlan,
  environment: Environment,
  log: EngineHooks['log'],
): Prepared | undefined {
  withoutSpotbugsEngineReport(plan.reportDir);
  const reason =
    plan.sources.length === 0 ? 'the module has no Java source' : spotbugsWholeReason(plan);
  if (reason !== undefined) {
    leftToSpotbugs(plan.reportDir, reason, { log });
  }
  if (reason !== undefined || reportedSources(plan).length === 0) {
    return undefined;
  }
  const lombok = lombokVersionIn(plan) !== undefined;
  const binary = findEngine(environment);
  const unavailable = unavailableReason(plan, binary);
  if (unavailable !== undefined) {
    notChecked(plan, { reason: unavailable, failed: false }, log);
  }
  return {
    binary: unavailable === undefined ? binary : undefined,
    lombok,
    patterns: enginePatterns(plan, lombok),
  };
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
    if (error instanceof HandBackError) {
      withoutSpotbugsEngineReport(plan.reportDir);
      handedBack(plan.reportDir, `the engine ${error.message}`, log);
      return false;
    }
    return failed(plan, error, log);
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
  if (binary !== undefined) {
    try {
      const collect = startReport(plan, lombok, {
        binary,
        environment,
        launch: buildCallLaunch(engineLaunch(hooks, 'blocking'), hooks.log),
      });
      if (!reported(plan, { patterns, collect }, hooks.log)) {
        return spotbugsDroppedArguments(plan.reportDir);
      }
    } catch (error) {
      failed(plan, error, hooks.log);
    }
  }
  return spotbugsArgumentsLeft(plan.reportDir, patterns, environment);
}

/**
 * The engine's SpotBugs patterns running next to SpotBugs. `arguments` are the ones the sequential
 * run would give SpotBugs, so it can start at once; `finish` waits for the engine and leaves its report
 * written: empty, with a notice, when the engine is off, cannot read the JDK or fails, since SpotBugs
 * does not run the engine's patterns in its place. It returns false only when the engine hands the module
 * back (a class file it cannot read or that does not match its source): SpotBugs then runs again with
 * `handBack`, the deliberate drops alone. When `alone` is true, nothing else is left for SpotBugs.
 */
export type SpotbugsEngineStart = {
  readonly arguments: readonly string[];
  readonly alone: boolean;
  readonly handBack: readonly string[];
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
  const alone = !spotbugsLeft(patterns, environment);
  if (binary === undefined) {
    return { arguments: added, alone, handBack: [], finish: () => true };
  }
  try {
    const collect = startReport(plan, lombok, {
      binary,
      environment,
      launch: buildCallLaunch(engineLaunch(hooks, 'detached'), hooks.log),
    });
    return {
      arguments: added,
      alone,
      handBack: spotbugsDroppedArguments(plan.reportDir),
      finish: () => reported(plan, { patterns, collect }, hooks.log),
    };
  } catch (error) {
    failed(plan, error, hooks.log);
    return { arguments: added, alone, handBack: [], finish: () => true };
  }
}
