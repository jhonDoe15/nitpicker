import { listOf, fieldOf } from '../../../../../../shared/values/readers.mts';
import type { KnipReport } from '../../../../preset/unused-api/test-only/typed/knip-types.mts';
import type { LoadedFolder } from '../../knip/entries/loaded/loaded-folders.mts';
import { type KnipOutcome, knipReportOf, knipReports } from '../../knip/knip-run.mts';
import type { QualityAreaOptions } from '../../typed/area-types.mts';
import type { KnipConfig } from '../../typed/policy.mts';
import { type TestOnlyRuns, testOnlyRuns } from '../unused-api.mts';

type DeadCodeRuns = {
  readonly normal: KnipReport;
  readonly testOnly: TestOnlyRuns;
  readonly testOnlyOutcomes: readonly KnipOutcome[];
};

function withLoadedFiles(config: KnipConfig, folders: readonly LoadedFolder[]): KnipConfig {
  const loaded = new Set(folders.flatMap(({ entries }) => entries));
  return loaded.size === 0 ? config : { ...config, entry: [...listOf(config['entry']), ...loaded] };
}

export function unusedFilesOf(normal: KnipReport): Set<unknown> {
  const listed = listOf(fieldOf(normal, 'issues')).flatMap((issue) =>
    listOf(fieldOf(issue, 'files')).map((entry) => fieldOf(entry, 'name')),
  );
  return new Set([...listOf(fieldOf(normal, 'files')), ...listed]);
}

function usedLoaders(normal: KnipReport, folders: readonly LoadedFolder[]): LoadedFolder[] {
  const unused = unusedFilesOf(normal);
  return folders.filter(({ by }) => !unused.has(by));
}

async function runWith(options: QualityAreaOptions, config: KnipConfig): Promise<DeadCodeRuns> {
  const testOnly = testOnlyRuns(options, config);
  const [normal, ...testOnlyOutcomes] = await knipReports(options, [config, ...testOnly.configs]);
  return { normal: knipReportOf(normal), testOnly, testOnlyOutcomes };
}

export async function runsWithLoadedFiles(
  options: QualityAreaOptions,
  config: KnipConfig,
  folders: readonly LoadedFolder[],
): Promise<DeadCodeRuns> {
  if (folders.length === 0) {
    return runWith(options, config);
  }
  const [first] = await knipReports(options, [config]);
  const used = usedLoaders(knipReportOf(first), folders);
  let runs = await runWith(options, withLoadedFiles(config, used));
  const rounds = [used];
  for (const known of rounds) {
    const next = usedLoaders(runs.normal, folders);
    if (next.length > known.length) {
      runs = await runWith(options, withLoadedFiles(config, next));
      rounds.push(next);
    }
  }
  return runs;
}
