import { rmSync } from 'node:fs';
import path from 'node:path';
import {
  archunitPatterns,
  collectArchunitResults,
  collectTestResults,
  runJacocoReport,
} from '../maven-tests.mts';
import { runPit } from '../pit/maven-pit.mts';
import { runPitTasks } from '../pit/pit-tasks.mts';
import { runMaven, TEST_RERUNS_OFF, testRerunArguments } from '../maven-command.mts';
import { springAotSkip } from '../spring/arch-rules-gate.mts';
import { isTestsTimeout, timedOutTests } from '../../adapters/red-base/tests-failed.mts';
import { copyTestResults, requireTestngRun } from '../results/maven-test-results.mts';
import { lifecycleArgs } from '../maven-project.mts';
import { jacocoPlugin } from '../maven-tools.mts';
import { relativeTo } from '../paths/module-paths.mts';
import { moduleName } from '../../builds/test-failures.mts';
import { type JavaEnvironment, type JavaPolicy } from '../../adapters/typed/java-values.mts';
import { fieldOf, fieldsOf } from '../../../../shared/values/readers.mts';
import type { PinnedTools } from '../../catalog/java-build.mts';
import type { MavenModule } from '../typed/maven-values.mts';
import type { SpawnSettings } from '../typed/module-run.mts';
import {
  dependencyFolder,
  dependencyListArguments,
  PROJECT_CHECKS_OFF,
  usesArchunit,
} from './maven-build-arguments.mts';
import type { BuiltOutputs } from './reuse/built-outputs.mts';
import {
  threadArguments,
  wasStopped,
  withSequentialRetry,
  type ReactorModule,
} from './parallel/parallel-build.mts';

type BuildRequest = SpawnSettings & {
  readonly projectRoot: string;
  readonly maven: string | undefined;
  readonly pinned: PinnedTools;
  readonly quick: boolean;
  readonly work: string;
  readonly modules: readonly MavenModule[];
  readonly reactor: readonly ReactorModule[];
  readonly environment: JavaEnvironment;
  readonly reruns?: readonly string[] | undefined;
  readonly selection?: readonly string[] | undefined;
  readonly built?: BuiltOutputs | undefined;
};
type TestRunsRequest = Parameters<typeof collectArchunitResults>[0] & {
  readonly projectRoot: string;
  readonly testRuntime: readonly string[];
  readonly retriesPass: boolean;
  readonly quick: boolean;
  readonly testsSkipped: boolean;
};
export type CoverageRun = Omit<Parameters<typeof runPit>[0], 'module' | 'scope' | 'deadline'> & {
  readonly module: MavenModule;
  readonly since: number;
  readonly testsRan: boolean;
  readonly projectRoot: string;
  readonly mutationScope: unknown;
  readonly mutationOff: boolean;
  readonly pitDeadline: number | undefined;
};
type GoalRequest = {
  readonly quick: boolean;
  readonly pinned: PinnedTools;
  readonly modules: readonly GoalModule[];
};
type GoalModule = Pick<
  MavenModule,
  'archunitIncludes' | 'coordinates' | 'jacocoAgentVersion' | 'runsFailsafe' | 'testSourceRoots'
>;

const OWN_JACOCO_EXEC = 'nitpicker-jacoco.exec';
const SKIP_TESTS = '-DskipTests';

function archunitTestFilter(modules: readonly GoalModule[]): string {
  const patterns = modules.flatMap((module) => archunitPatterns(module.archunitIncludes));
  return [...new Set(patterns.map((pattern) => pattern.replace(/\.class$/u, '')))].join(',');
}

export function buildGoals({ quick, pinned, modules }: GoalRequest): string[] {
  if (quick && !usesArchunit(modules)) {
    return ['test', SKIP_TESTS];
  }
  if (quick) {
    return [
      'test',
      `-Dtest=${archunitTestFilter(modules)}`,
      '-Dsurefire.failIfNoSpecifiedTests=false',
      '-DfailIfNoSpecifiedTests=false',
      '-DfailIfNoTests=false',
    ];
  }
  return [
    `${jacocoPlugin(pinned, modules)}:prepare-agent`,
    `-Djacoco.destFile=\${project.build.directory}/${OWN_JACOCO_EXEC}`,
    ...lifecycleArgs(modules),
  ];
}

export function jacocoExecFiles(module: MavenModule): string[] {
  return [path.join(module.buildDirectory, OWN_JACOCO_EXEC), ...module.jacocoDestFiles];
}

export function readTestRuns({
  projectRoot,
  testRuntime,
  retriesPass,
  quick,
  testsSkipped,
  ...run
}: TestRunsRequest): ReturnType<typeof collectTestResults> {
  if (quick || testsSkipped) {
    collectArchunitResults(run);
    return { testsRan: false, failure: undefined };
  }
  const results = collectTestResults({
    ...run,
    retriesPass,
    moduleName: moduleName(relativeTo(projectRoot, run.module.basedir)),
  });
  requireTestngRun({ ...run, testRuntime });
  if (run.module.testReportFolders === undefined || results.failure === undefined) {
    copyTestResults(run);
  }
  return results;
}

function mutate(run: Parameters<typeof runPit>[0] & { readonly module: MavenModule }): void {
  const tasks = run.module.answered?.mutationRuns;
  if (tasks === undefined) {
    runPit(run);
    return;
  }
  runPitTasks(run, tasks);
}

export function runCoverageTools({
  since,
  testsRan,
  projectRoot,
  mutationScope,
  mutationOff,
  pitDeadline,
  ...run
}: CoverageRun): void {
  runJacocoReport({ ...run, execFiles: jacocoExecFiles(run.module), since, testsRan });
  if (!mutationOff) {
    mutate({ ...run, scope: { projectRoot, mutationScope }, deadline: pitDeadline });
  }
}

function compileSkips(built: BuiltOutputs | undefined, testsSkipped: boolean): string[] {
  if (built === undefined) {
    return ['-Dmaven.test.skip=false'];
  }
  return ['-Dmaven.main.skip=true', `-Dmaven.test.skip=${String(testsSkipped)}`];
}

export function buildAndTest(request: BuildRequest): void {
  if (request.built === undefined) {
    runBuild(request);
    return;
  }
  try {
    runBuild(request);
  } catch (error) {
    if (wasStopped(error)) {
      throw error;
    }
    request.built.discard();
    rmSync(dependencyFolder(request.work), { recursive: true, force: true });
    runBuild({ ...request, built: undefined });
  }
}

function runBuild({
  projectRoot,
  maven,
  work,
  pinned,
  modules,
  reactor,
  environment,
  spawn,
  timeoutMs,
  quick,
  selection = [],
  reruns = TEST_RERUNS_OFF,
  built,
}: BuildRequest): void {
  const goals = buildGoals({ quick, pinned, modules });
  const skipsTests = goals.includes(SKIP_TESTS);
  const threads = skipsTests ? threadArguments({ projectRoot, reactor, environment }) : [];
  withSequentialRetry(threads, {
    work,
    build: (parallel) => {
      runMaven({
        projectRoot,
        maven,
        spawn,
        timeoutMs,
        length: quick ? 'short' : 'long',
        args: [
          ...parallel,
          '--quiet',
          '--fail-at-end',
          ...selection,
          ...goals,
          ...dependencyListArguments(work),
          '-Dmaven.test.failure.ignore=true',
          ...(skipsTests ? [] : ['-DskipTests=false']),
          ...compileSkips(built, skipsTests),
          ...reruns,
          ...PROJECT_CHECKS_OFF,
          ...springAotSkip(modules),
        ],
      });
    },
  });
}

export function buildOrSkipTests(build: BuildRequest, policy: JavaPolicy): unknown[] {
  try {
    buildAndTest(build);
    return [];
  } catch (error) {
    if (!isTestsTimeout(error, policy)) {
      throw error;
    }
    buildAndTest({ ...build, quick: true, reactor: [] });
    return [timedOutTests(fieldOf(error, 'timedOut'))];
  }
}

export function testReruns(configs: unknown): string[] {
  return testRerunArguments(fieldsOf(fieldOf(fieldOf(configs, 'tests'), 'arguments')));
}
