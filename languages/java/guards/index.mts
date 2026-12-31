import { readCpdFindings } from './cpd-duplicates.mts';
import { readDependencyFindings } from './dependencies.mts';
import { readForbiddenApiFindings } from './forbidden-apis.mts';
import { readLintFindings } from './javac-lint.mts';
import { liesInProject, type GuardModule } from '../builds/paths/module-path.mts';
import type { JavaManifest } from '../builds/typed/java-manifest.mts';
import { textsOf } from '../../../shared/values/readers.mts';
import { memoized } from '../../../shared/values/caching/memoized.mts';
import type { JavaFinding } from '../adapters/typed/java-values.mts';

type GuardReports = {
  readonly reportRoot: string;
  readonly projectRoot: string;
  readonly manifest: JavaManifest;
  readonly module?: GuardModule | undefined;
  readonly locate: Parameters<typeof readForbiddenApiFindings>[1]['locate'];
};

export function readGuardFindings({
  reportRoot,
  projectRoot,
  manifest,
  module,
  locate,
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
    ...readCpdFindings(reportRoot, {
      projectRoot,
      sourceRoots,
      testRoots: manifest.testSourceRoots ?? [],
      module,
    }),
    ...readDependencyFindings(reportRoot),
  ];
  const inProject = memoized((file: string) => liesInProject(file, module));
  return findings.filter((finding) => inProject(finding.path));
}
