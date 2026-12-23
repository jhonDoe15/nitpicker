import { realpathSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import type { ModuleDiagnostic, Reporter } from 'vitest/node';
import { type Durations, readDurations } from './sequencer.mts';
import { durationFile } from './duration-profile.mts';
import { appendAll } from '../../shared/lists/lists.mts';

const repositoryRoot = path.resolve(import.meta.dirname, '..', '..');
const RECORDED_ABOVE_SECONDS = 1;

type DurationParts = Pick<
  ModuleDiagnostic,
  'environmentSetupDuration' | 'prepareDuration' | 'collectDuration' | 'setupDuration' | 'duration'
>;

export type MeasuredModule = { readonly moduleId: string; readonly diagnostic: DurationParts };

const secondsOf = (diagnostic: DurationParts): number =>
  Math.ceil(
    (diagnostic.environmentSetupDuration +
      diagnostic.prepareDuration +
      diagnostic.collectDuration +
      diagnostic.setupDuration +
      diagnostic.duration) /
      1000,
  );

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

async function recordDurations(argv: readonly string[]): Promise<void> {
  const file = durationFile(process.env);
  const { parseCLI, startVitest } = await import('vitest/node');
  const { filter, options } = parseCLI(['vitest', 'run', ...argv]);
  const modules: MeasuredModule[] = [];
  const reporter: Reporter = {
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
  const vitest = await startVitest('test', filter, {
    ...options,
    config: path.join(repositoryRoot, 'vitest.config.mts'),
    run: true,
    reporters: ['default', reporter],
  });
  await vitest.close();
  if (process.exitCode !== undefined && process.exitCode !== 0) {
    return;
  }
  const durations = mergeDurations(readDurations(file), modules, repositoryRoot);
  writeFileSync(file, `${JSON.stringify(durations, null, 2)}\n`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(realpathSync(process.argv[1])).href) {
  await recordDurations(process.argv.slice(2));
}
