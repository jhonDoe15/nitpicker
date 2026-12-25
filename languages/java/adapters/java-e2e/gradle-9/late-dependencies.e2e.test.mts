import { appendFileSync, cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { collectJavaFindings } from '../../java-diff.mts';
import type { JavaFinding } from '../../typed/java-values.mts';
import { type Runs, ranOf } from '../test-support/views/runs.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const GRADLE_9 = '9.5.1';
const fixture = path.join(import.meta.dirname, '../../fixtures/gradle-project');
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
const temporary: string[] = [];

function projectOf(): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-late-dependencies-'));
  temporary.push(root);
  cpSync(fixture, root, { recursive: true });
  appendFileSync(path.join(root, 'settings.gradle'), "\ninclude 'consumer'\n");
  const sources = path.join(root, 'consumer', 'src', 'main', 'java', 'demo');
  mkdirSync(sources, { recursive: true });
  writeFileSync(path.join(sources, 'Consumer.java'), 'package demo;\n\nclass Consumer {}\n');
  writeFileSync(path.join(root, 'consumer', 'build.gradle'), DEPENDENCIES_READ_BY_RESOLVING);
  const wrapped = spawnSync(
    gradle,
    ['--quiet', '--no-configuration-cache', 'wrapper', '--gradle-version', GRADLE_9],
    { cwd: root, encoding: 'utf8', timeout: 120_000 },
  );
  if (wrapped.status !== 0) {
    throw new Error(`gradle wrapper failed:\n${wrapped.stdout}${wrapped.stderr}`);
  }
  return root;
}

afterAll(() => {
  for (const root of temporary.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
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
