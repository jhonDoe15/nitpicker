import path from 'node:path';
import { readCpdFindings, type CpdParses } from './cpd-duplicates.mts';
import { readDependencyFindings } from './dependencies.mts';
import type { DependencyUsage } from '../builds/classes/usage/engine-usage.mts';
import { readForbiddenApiFindings } from './forbidden-apis.mts';
import { readLintFindings } from './javac-lint.mts';
import {
  inModule,
  isWholeFolder,
  liesInProject,
  type GuardModule,
} from '../builds/paths/module-path.mts';
import { isGeneratedJvm } from '../adapters/generated/generated-sources.mts';
import type { JavaManifest } from '../builds/typed/java-manifest.mts';
import { textsOf } from '../../../shared/values/readers.mts';
import { memoized } from '../../../shared/values/caching/memoized.mts';
import type { JavaFinding } from '../adapters/typed/java-values.mts';

type GuardReports = {
  readonly reportRoot: string;
  readonly projectRoot: string;
  readonly reactorRoot?: string | undefined;
  readonly manifest: JavaManifest;
  readonly module?: GuardModule | undefined;
  readonly locate: Parameters<typeof readForbiddenApiFindings>[1]['locate'];
  readonly dependencyUsage?: DependencyUsage | undefined;
  readonly cpdParses?: CpdParses | undefined;
};

function readClonesFromBuildRoot({
  reportRoot,
  projectRoot,
  reactorRoot,
  manifest,
  module,
  cpdParses,
}: Omit<GuardReports, 'locate' | 'reactorRoot'> & { readonly reactorRoot: string }): JavaFinding[] {
  const folder = path.relative(reactorRoot, projectRoot).split(path.sep).join('/');
  const fromRoot = folder === '' ? module?.modulePath : undefined;
  function rootsOf(roots: unknown): string[] {
    return textsOf(roots).map((root) => inModule(folder, root));
  }
  const findings = readCpdFindings(reportRoot, {
    parses: cpdParses,
    projectRoot: reactorRoot,
    sourceRoots: rootsOf(manifest.sourceRoots),
    testRoots: rootsOf(manifest.testSourceRoots),
    module: folder === '' ? module : { moduleDir: folder },
    isGenerated: memoized((file: string) => isGeneratedJvm(reactorRoot, inModule(fromRoot, file))),
  });
  return findings.map((finding) =>
    folder === '' || isWholeFolder(finding.path)
      ? finding
      : { ...finding, path: path.posix.relative(folder, finding.path) },
  );
}

export function readGuardFindings({
  reportRoot,
  projectRoot,
  reactorRoot = projectRoot,
  manifest,
  module,
  locate,
  dependencyUsage,
  cpdParses,
}: GuardReports): JavaFinding[] {
  const sourceRoots = textsOf(manifest.sourceRoots);
  const findings: readonly JavaFinding[] = [
    ...readLintFindings(reportRoot, {
      projectRoot,
      sourceRoots,
      testRoots: manifest.testSourceRoots ?? [],
      module,
    }),
    ...readForbiddenApiFindings(reportRoot, { locate, projectRoot }),
    ...readClonesFromBuildRoot({
      reportRoot,
      projectRoot,
      reactorRoot,
      manifest,
      module,
      cpdParses,
    }),
    ...readDependencyFindings(reportRoot, dependencyUsage),
  ];
  const inProject = memoized((file: string) => liesInProject(file, module));
  return findings.filter((finding) => inProject(finding.path));
}
