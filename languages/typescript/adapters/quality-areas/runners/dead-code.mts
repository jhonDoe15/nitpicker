import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import { readHeadPolicy, readLayout } from '../../../preset/head-policy.mts';
import { knipConfigOf } from '../../../preset/typed/tool-config/tool-config-guards.mts';
import type { KnipConfig } from '../../../preset/unused-api/test-only/typed/knip-types.mts';
import { spawnedEntryFiles } from '../../dependency-graph/spawned-entries.mts';
import type { Finding } from '../../static-checks/shared.mts';
import type { Layout } from '../../typed/head-policy.mts';
import { loadedFolders } from '../knip/entries/loaded/loaded-folders.mts';
import { withProjectKnipConfig } from '../knip/knip-run.mts';
import { withPackageEntries } from '../knip/package-entries.mts';
import { calledFromGradle } from '../knip/report/gradle-called.mts';
import { loadedByName } from '../knip/report/loaded-by-name.mts';
import { rootListedConfigDependency } from '../knip/report/root-listed.mts';
import { normalizeDeadCode, withDeadCodeSourceHashes } from '../reporting/dead-code.mts';
import type { QualityAreaOptions } from '../typed/area-types.mts';
import { layoutKnipConfig } from '../typed/repository.mts';
import { parseReportJson } from '../typed/tooling.mts';
import { runsWithLoadedFiles, unusedFilesOf } from './loaded/loaded-files-runs.mts';

function withSpawnedEntries(config: KnipConfig, projectRoot: string): KnipConfig {
  return {
    ...config,
    entry: [...listOf(fieldOf(config, 'entry')), ...spawnedEntryFiles(projectRoot)],
  };
}

function deadCodeConfig(options: QualityAreaOptions, layout: Layout): KnipConfig {
  return withPackageEntries(
    withProjectKnipConfig(
      withSpawnedEntries(
        layoutKnipConfig(
          knipConfigOf(
            parseReportJson(
              readFileSync(
                path.join(options.policyRoot, 'languages/typescript/preset/defaults/knip.json'),
                'utf8',
              ),
            ),
          ),
          layout,
        ),
        options.projectRoot,
      ),
    ),
    {
      projectRoot: options.projectRoot,
      layout,
      environment: options.environment,
    },
  );
}

export async function runDeadCode(options: QualityAreaOptions): Promise<Finding[]> {
  const layout = readLayout();
  const { normal, testOnly, testOnlyOutcomes } = await runsWithLoadedFiles(
    options,
    deadCodeConfig(options, layout),
    loadedFolders(options, layout),
  );
  const isRootListed = rootListedConfigDependency(options.projectRoot);
  const isLoadedByName = loadedByName(options, layout, unusedFilesOf(normal));
  const isCalledFromGradle = calledFromGradle(options.projectRoot);
  return [
    ...normalizeDeadCode(
      withDeadCodeSourceHashes(normal, options.projectRoot),
      options.analyzerName,
      { exceptions: readHeadPolicy().exceptions },
    ).filter((finding) => !(isRootListed(finding) || isLoadedByName(finding))),
    ...testOnly.findings(normal, testOnlyOutcomes),
  ].filter((finding) => !isCalledFromGradle(finding));
}
