import { readCpdFindings } from './cpd-duplicates.mts';
import { readDependencyFindings } from './dependencies.mts';
import type { DependencyUsage } from '../builds/classes/usage/engine-usage.mts';
import { readForbiddenApiFindings } from './forbidden-apis.mts';
import { readLintFindings } from './javac-lint.mts';
import { inModule, liesInProject, type GuardModule } from '../builds/paths/module-path.mts';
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
};

export function readGuardFindings({
  reportRoot,
  projectRoot,
  reactorRoot = projectRoot,
  manifest,
  module,
  locate,
  dependencyUsage,
}: GuardReports): JavaFinding[] {
  const sourceRoots = textsOf(manifest.sourceRoots);
  const isGenerated = memoized((file: string) =>
    isGeneratedJvm(reactorRoot, inModule(module?.modulePath, file)),
  );
  const findings: readonly JavaFinding[] = [
    ...readLintFindings(reportRoot, {
      projectRoot,
      sourceRoots,
      testRoots: manifest.testSourceRoots ?? [],
      module,
    }),
    ...readForbiddenApiFindings(reportRoot, { locate, projectRoot }),
    ...readCpdFindings(reportRoot, {
      projectRoot,
      sourceRoots,
      testRoots: manifest.testSourceRoots ?? [],
      module,
      isGenerated,
    }),
    ...readDependencyFindings(reportRoot, dependencyUsage),
  ];
  const inProject = memoized((file: string) => liesInProject(file, module));
  return findings.filter((finding) => inProject(finding.path));
}
