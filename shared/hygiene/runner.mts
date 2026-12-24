import { existsSync } from 'node:fs';
import { REPOSITORY_HYGIENE_TOOL, collectRepositoryFindings } from './files/repository-files.mts';
import { runCheckCli } from './cli.mts';
import { engineTestFindings } from './engine/engine-test-rules.mts';
import { newMemberFindings } from './engine/new-members.mts';
import { engineMigrationFindings } from './migrations/engine/engine-migrations.mts';
import { hardcodedNameFindings } from './migrations/hardcoded-names.mts';
import { fieldLimitFindings } from './limits/field-limits.mts';
import { foreignKeyIndexFindings } from './schema/foreign-key-index.mts';
import { migrationOrderFindings } from './migrations/migration-order.mts';
import { withoutExcepted, withoutExcluded } from './rules.mts';
import { trackedFiles } from './tracked-files.mts';
import { lintSuppressedEverywhereFindings } from './java-lint/everywhere-findings.mts';
import { minifiedBundleFindings } from './bundles/minified-bundles.mts';
import { pmdXPathMistakeFindings } from './pmd-xpath/xpath-findings.mts';
import { muslAllocatorFindings } from './rust/musl-allocators.mts';
import { endToEndOnlyFindings } from './layers/end-to-end-only.mts';
import { layersFolder, TEST_LAYERS_VARIABLE } from './layers/layer-reports.mts';
import type {
  CheckCliInput,
  CheckOptions,
  HygieneCheck,
  ParseYaml,
  RepositoryContext,
} from './check-types.mts';
import type { Finding } from '../values/findings.mts';

function collectRepositoryHygiene(context: RepositoryContext): Finding[] {
  return [
    ...collectRepositoryFindings(context),
    ...migrationOrderFindings(REPOSITORY_HYGIENE_TOOL, context),
    ...engineMigrationFindings(REPOSITORY_HYGIENE_TOOL, context),
    ...engineTestFindings(REPOSITORY_HYGIENE_TOOL, context),
    ...newMemberFindings(REPOSITORY_HYGIENE_TOOL, context),
    ...hardcodedNameFindings(REPOSITORY_HYGIENE_TOOL, context),
    ...foreignKeyIndexFindings(REPOSITORY_HYGIENE_TOOL, context),
    ...fieldLimitFindings(REPOSITORY_HYGIENE_TOOL, context),
    ...muslAllocatorFindings(REPOSITORY_HYGIENE_TOOL, context),
    ...minifiedBundleFindings(REPOSITORY_HYGIENE_TOOL, context),
    ...lintSuppressedEverywhereFindings(REPOSITORY_HYGIENE_TOOL, context),
    ...pmdXPathMistakeFindings(REPOSITORY_HYGIENE_TOOL, context),
    ...endToEndOnlyFindings(REPOSITORY_HYGIENE_TOOL, context),
  ];
}

const CHECKS: Readonly<Record<string, (context: RepositoryContext) => Finding[]>> = {
  [REPOSITORY_HYGIENE_TOOL]: collectRepositoryHygiene,
};

function baseFilesOf(
  baselineRoot: string | undefined,
  exclude: readonly string[] | undefined,
): string[] | undefined {
  return baselineRoot === undefined || !existsSync(baselineRoot)
    ? undefined
    : withoutExcluded(trackedFiles(baselineRoot), exclude);
}

function testLayersOf(
  liveRoot: string | undefined,
  value: string | undefined,
): RepositoryContext['testLayers'] {
  const folder = liveRoot === undefined ? undefined : layersFolder(liveRoot, value);
  return folder === undefined || liveRoot === undefined ? undefined : { folder, liveRoot };
}

export function runHygieneCheck({
  check,
  projectRoot,
  policy = {},
  baselineRoot,
  parseYaml,
  testLayers,
  liveRoot,
}: HygieneCheck): Finding[] {
  const collect = check !== undefined && Object.hasOwn(CHECKS, check) ? CHECKS[check] : undefined;
  if (collect === undefined) {
    throw new Error(`Unknown hygiene check: ${String(check)}`);
  }
  const root = projectRoot ?? process.cwd();
  const files = withoutExcluded(trackedFiles(root), policy.exclude);
  const baseFiles = baseFilesOf(baselineRoot, policy.exclude);
  return withoutExcepted(
    collect({
      projectRoot: root,
      files,
      baselineRoot,
      baseFiles,
      parseYaml,
      testLayers: testLayersOf(liveRoot, testLayers),
    }),
    policy.exceptions,
  );
}

export function runHygieneCli(
  cli: Omit<CheckCliInput, 'runCheck' | 'label'> & { readonly parseYaml?: ParseYaml | undefined },
): number {
  return runCheckCli({
    ...cli,
    runCheck: (options: CheckOptions) =>
      runHygieneCheck({
        ...options,
        parseYaml: cli.parseYaml,
        testLayers: cli.environment[TEST_LAYERS_VARIABLE],
      }),
    label: 'Hygiene',
  });
}
