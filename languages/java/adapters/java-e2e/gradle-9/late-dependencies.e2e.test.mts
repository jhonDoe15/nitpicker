import { appendFileSync, mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { collectJavaFindings } from '../../java-diff.mts';
import type { JavaFinding } from '../../typed/java-values.mts';
import { projectCopies, withGradle9Wrapper } from '../test-support/views/gradle-9.mts';
import { type Runs, ranOf } from '../test-support/views/runs.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const projects = projectCopies();
const DEPENDENCIES_READ_BY_RESOLVING = `
plugins { id 'java' }
configurations {
    tools { canBeConsumed = false }
    derived { canBeConsumed = false }
}
dependencies { tools project(':') }
def later = objects.listProperty(Dependency)
later.set(provider {
    configurations.tools.incoming.resolutionResult.allComponents
    []
})
configurations.derived.dependencies.addAllLater(later)
configurations.implementation.dependencies.addAllLater(later)
`;
function projectOf(): string {
  const root = projects.copy('nitpicker-late-dependencies-');
  appendFileSync(path.join(root, 'settings.gradle'), "\ninclude 'consumer'\n");
  const sources = path.join(root, 'consumer', 'src', 'main', 'java', 'demo');
  mkdirSync(sources, { recursive: true });
  writeFileSync(path.join(sources, 'Consumer.java'), 'package demo;\n\nclass Consumer {}\n');
  writeFileSync(path.join(root, 'consumer', 'build.gradle'), DEPENDENCIES_READ_BY_RESOLVING);
  return withGradle9Wrapper(gradle, root);
}

afterAll(() => {
  projects.remove();
});

describe.skipIf(!enabled)(
  'Java preset on a build where a plugin adds dependencies by resolving a configuration',
  () => {
    const runs: Runs<'gradle9', readonly JavaFinding[]> = {};
    beforeAll(() => {
      runs.gradle9 = collectJavaFindings(projectOf(), { policy: {} });
    }, 300_000);

    it('runs on Gradle 9, where resolving for another project without its lock is an error', () => {
      expect(
        ranOf(runs, 'gradle9').filter(({ classification }) => classification === 'tool-error'),
      ).toEqual([]);
    });
  },
);
