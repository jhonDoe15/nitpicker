import { writeFile } from 'node:fs/promises';
import path from 'node:path';
import type { CliOptions, ModuleDiagnostic } from 'vitest/node';
import { type Durations, readDurations } from './sequencer.mts';
import { durationFile } from './duration-profile.mts';
import { appendAll } from '../../shared/lists/lists.mts';
import { whenInvoked } from '../../shared/entry/when-invoked.mjs';

const repositoryRoot = path.resolve(import.meta.dirname, '..', '..');
const RECORDED_ABOVE_SECONDS = 1;

type DurationParts = Pick<
  ModuleDiagnostic,
  'environmentSetupDuration' | 'prepareDuration' | 'collectDuration' | 'setupDuration' | 'duration'
>;

export type MeasuredModule = { readonly moduleId: string; readonly diagnostic: DurationParts };

function secondsOf(diagnostic: DurationParts): number {
  return Math.ceil(
    (diagnostic.environmentSetupDuration +
      diagnostic.prepareDuration +
      diagnostic.collectDuration +
      diagnostic.setupDuration +
      diagnostic.duration) /
      1000,
  );
}

export function mergeDurations(
  previous: Durations,
  modules: readonly MeasuredModule[],
  root: string,
): Record<string, number> {
  const measured = new Map(
    modules.map(({ moduleId, diagnostic }) => [
      path.relative(root, moduleId).split(path.sep).join('/'),
      secondsOf(diagnostic),
    ]),
  );
  const kept = [...previous].filter(([file]) => !measured.has(file));
  const recorded = [...measured].filter(([, seconds]) => seconds > RECORDED_ABOVE_SECONDS);
  return Object.fromEntries(
    [...kept, ...recorded].toSorted(([left], [right]) => left.localeCompare(right)),
  );
}

export type ReportedModule = { readonly moduleId: string; diagnostic(): DurationParts };

type RunReporter = { onTestRunEnd(testModules: readonly ReportedModule[]): void };

type TestRun = (argv: readonly string[], reporter: RunReporter) => Promise<boolean>;

export async function recordDurations(
  argv: readonly string[],
  file: string,
  runTests: TestRun,
): Promise<void> {
  const modules: MeasuredModule[] = [];
  const reporter: RunReporter = {
    onTestRunEnd: (testModules) => {
      appendAll(
        modules,
        testModules.map((testModule) => ({
          moduleId: testModule.moduleId,
          diagnostic: testModule.diagnostic(),
        })),
      );
    },
  };
  if (!(await runTests(argv, reporter))) {
    return;
  }
  const durations = mergeDurations(readDurations(file), modules, repositoryRoot);
  await writeFile(file, `${JSON.stringify(durations, null, 2)}\n`);
}

type VitestNode = Pick<typeof import('vitest/node'), 'parseCLI'> & {
  startVitest(
    mode: 'test',
    filter: string[],
    options: CliOptions & { readonly reporters: ['default', RunReporter] },
  ): Promise<{ close(): Promise<void> }>;
};

export async function runVitest(
  argv: readonly string[],
  reporter: RunReporter,
  load: () => Promise<VitestNode>,
): Promise<boolean> {
  const node = await load();
  const { filter, options } = node.parseCLI(['vitest', 'run', ...argv]);
  const vitest = await node.startVitest('test', filter, {
    ...options,
    config: path.join(repositoryRoot, 'vitest.config.mts'),
    run: true,
    reporters: ['default', reporter],
  });
  await vitest.close();
  return process.exitCode === undefined || process.exitCode === 0;
}

await whenInvoked(import.meta.url, (argv) =>
  recordDurations(argv, durationFile(process.env), (args, reporter) =>
    runVitest(args, reporter, () => import('vitest/node')),
  ),
);
