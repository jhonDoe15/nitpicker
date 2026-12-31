import { existsSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runJava } from '../maven-command.mts';
import { mavenBudget } from '../../adapters/gradle-wrapper/gradle-budget.mts';
import { nitpickerPitArguments } from '../../adapters/tool-config/declared/pit-declared.mts';
import { pitHistoryArguments } from '../../builds/pit-history/pit-history.mts';
import { writePitFailure } from '../../builds/pit-failure/pit-failure.mts';
import {
  writeSkippedTests,
  writeUnmutatedFailures,
} from '../../builds/pit-failure/pit-skipped.mts';
import { baseRetryStopped, writeRetryStopped } from '../../builds/pit-failure/retry-stopped.mts';
import { classFiles, pitClasspath, pitTests } from '../maven-tests.mts';
import { mutationThreads, toolSlots } from '../parallel/slots/tool-slots.mts';
import { type PitScope, pitRunTargets } from './pit-scope.mts';
import { fieldOf, messageOf, textOf, textsOf } from '../../../../shared/values/readers.mts';
import type { PitHistory } from '../../builds/pit-history/pit-history.mts';
import type { ToolClasspaths } from '../typed/kotlin-types.mts';
import type { Classpaths, MavenModule } from '../typed/maven-values.mts';
import type { SpawnSettings } from '../typed/module-run.mts';

type PitOptions = SpawnSettings & {
  readonly module: Pick<
    MavenModule,
    'basedir' | 'outputDirectory' | 'testOutputDirectory' | 'sourceRoots' | 'testJvmArgs'
  > & { readonly buildDirectory?: string | undefined };
  readonly reportDir: string;
  readonly tools: ToolClasspaths;
  readonly classpaths: Pick<Classpaths, 'testRuntime'>;
  readonly configs: unknown;
  readonly isArchunit: (className: string) => boolean;
  readonly history?: PitHistory | undefined;
  readonly scope?: PitScope | undefined;
  readonly deadline?: number | undefined;
  /** One test task of several, or of a Gradle build: its test classes, history file and report subfolder. */
  readonly task?: PitTask | undefined;
};
type PitTask = {
  readonly tests: readonly string[];
  readonly history: string;
  readonly part: string;
  /** The JVM the test task runs on, when it is not the one on the PATH. */
  readonly java?: string | undefined;
  /** More PIT options that the task's own settings ask for, such as the tags it runs. */
  readonly options?: readonly string[] | undefined;
};
type PitRun = { readonly pitDir: string; readonly targets: readonly string[] };
type PitLimit = PitRun & { readonly limit: number };
type PitAttempt = PitLimit & { readonly extra?: readonly string[] };
type PitReport = PitRun & { readonly report: string };

const MINUTE_MS = 60_000;
const BASE_RETRY_STOPPED =
  'PIT did not run again without them: the same test classes failed on the base, where PIT ' +
  'without them did not finish in time. Set NITPICKER_MAVEN_TIMEOUT_MINUTES to give PIT more time';
const OFF = 'false';

export function pitTimeoutMs(
  timeoutMs: number = mavenBudget().commandTimeoutMs,
  deadline: number = Number.POSITIVE_INFINITY,
  now: number = Date.now(),
): number {
  return Math.min(timeoutMs, Math.floor((deadline - now) / MINUTE_MS) * MINUTE_MS);
}

function notStarted(basedir: string): string {
  return (
    `PIT was not started in ${basedir}: less than a minute of the Java analyzer's time ` +
    'limit was left. Set NITPICKER_MAVEN_TIMEOUT_MINUTES, or analyzerTimeoutMinutes when the ' +
    'config sets it, to give the Java analyzer more time'
  );
}

export function javaArgumentFile(args: readonly string[]): string {
  return args
    .map((argument) => {
      const escaped = argument
        .replaceAll('\\', '\\\\')
        .replaceAll('"', '\\"')
        .replaceAll('\n', '\\n')
        .replaceAll('\r', '\\r');
      return `"${escaped}"\n`;
    })
    .join('');
}

function pitArgLine(pitDir: string, args: readonly string[]): string[] {
  if (args.length === 0) {
    return [];
  }
  const file = path.join(pitDir, 'jvm-arguments');
  writeFileSync(file, javaArgumentFile(args));
  const quote = file.includes('"') ? "'" : '"';
  return ['--argLine', `${quote}@${file}${quote}`];
}

function existingJoined(entries: readonly string[]): string {
  return [...new Set(entries)].filter((entry) => existsSync(entry)).join(',');
}

function threadArguments(settings: readonly string[], testJvmArgs: readonly string[]): string[] {
  if (settings.includes('--threads')) {
    return [];
  }
  const flags = [...settings.flatMap((value) => value.split(',')), ...testJvmArgs];
  return ['--threads', String(mutationThreads(toolSlots(), flags))];
}

function pitArguments(options: PitOptions, { pitDir, targets }: PitRun): string[] {
  const { module, classpaths, configs, history, isArchunit } = options;
  const pitConfig = fieldOf(fieldOf(configs, 'pit'), 'arguments');
  const tests = options.task?.tests ?? pitTests(module.testOutputDirectory, isArchunit);
  const settings = textsOf(pitConfig ?? nitpickerPitArguments());
  return [
    ...['--reportDir', pitDir, '--targetClasses', targets.join(',')],
    ...['--targetTests', tests.join(',')],
    ...['--sourceDirs', module.sourceRoots.filter((root) => existsSync(root)).join(',')],
    ...['--classPath', existingJoined(classpaths.testRuntime)],
    ...['--mutableCodePaths', module.outputDirectory],
    ...['--outputFormats', 'XML', '--timestampedReports', OFF],
    ...settings,
    ...threadArguments(settings, module.testJvmArgs),
    ...['--failWhenNoMutations', OFF, '--verbose', OFF],
    ...pitArgLine(pitDir, module.testJvmArgs),
    ...(options.task?.options ?? []),
    ...pitHistoryArguments(history, module.buildDirectory, options.task?.history),
  ];
}

function pitAttempt(options: PitOptions, { pitDir, limit, targets, extra = [] }: PitAttempt): void {
  runJava({
    tool: 'PIT',
    ...(options.task?.java === undefined ? {} : { java: options.task.java }),
    classpath: pitClasspath(options.tools, options.classpaths.testRuntime),
    mainClass: 'org.pitest.mutationtest.commandline.MutationCoverageReport',
    args: [...pitArguments(options, { pitDir, targets }), ...extra],
    cwd: options.module.basedir,
    accept: (result) => result.status === 0,
    environment: 'without-engine-log',
    spawn: options.spawn,
    timeoutMs: limit,
  });
}

function failureOutput(error: unknown): string {
  const output = fieldOf(error, 'output');
  if (output !== undefined) {
    return textOf(output);
  }
  return messageOf(error);
}

function pitRan(options: PitOptions, { pitDir, limit, targets }: PitLimit): boolean {
  const started = performance.now();
  try {
    pitAttempt(options, { pitDir, limit, targets });
    return true;
  } catch (error) {
    const output = failureOutput(error);
    if (!writeUnmutatedFailures(pitDir, output)) {
      writePitFailure(pitDir, error);
      return false;
    }
    if (baseRetryStopped(pitDir, options.history, output)) {
      writePitFailure(pitDir, BASE_RETRY_STOPPED);
      return false;
    }
    const left = Math.min(timeLeftMs(options), limit - Math.floor(performance.now() - started));
    return retriedWithoutFailingTests(options, { pitDir, targets, limit: left }, { error, output });
  }
}

function retriedWithoutFailingTests(
  options: PitOptions,
  run: PitLimit,
  first: { readonly error: unknown; readonly output: string },
): boolean {
  if (run.limit < MINUTE_MS) {
    writePitFailure(run.pitDir, first.error);
    return false;
  }
  const started = performance.now();
  try {
    pitAttempt(options, { ...run, extra: ['--skipFailingTests'] });
    writeSkippedTests(run.pitDir);
    return true;
  } catch (retryError) {
    if (performance.now() - started >= run.limit) {
      writeRetryStopped(run.pitDir, first.output);
    }
    writePitFailure(run.pitDir, retryError);
    return false;
  }
}

export function runPit(options: PitOptions): void {
  const { module, scope } = options;
  const pitDir = path.join(options.reportDir, 'pit', options.task?.part ?? '');
  rmSync(pitDir, { recursive: true, force: true });
  mkdirSync(pitDir, { recursive: true });
  const report = path.join(pitDir, 'mutations.xml');
  if (classFiles(module.outputDirectory).length === 0) {
    return;
  }
  const targets = pitRunTargets(module, scope);
  if (targets.length === 0) {
    writeFileSync(report, '<mutations/>');
    return;
  }
  mutate(options, { pitDir, report, targets });
}

function timeLeftMs(options: PitOptions): number {
  return pitTimeoutMs(options.timeoutMs, options.deadline);
}

function mutate(options: PitOptions, { pitDir, report, targets }: PitReport): void {
  const limit = timeLeftMs(options);
  if (limit < MINUTE_MS) {
    writePitFailure(pitDir, notStarted(options.module.basedir));
    return;
  }
  if (pitRan(options, { pitDir, limit, targets }) && !existsSync(report)) {
    writeFileSync(report, '<mutations/>');
  }
}
