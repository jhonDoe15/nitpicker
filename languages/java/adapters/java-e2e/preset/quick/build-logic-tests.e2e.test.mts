import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { collectJavaFindings } from '../../../java-diff.mts';
import { projectCopies } from '../../test-support/views/gradle-9.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const projects = projectCopies();
const TESTED_BUILD_LOGIC = `plugins { id 'java' }
tasks.named('test') { doFirst { throw new GradleException('the build logic tests ran') } }
tasks.named('jar') { dependsOn 'check' }
`;

function projectWithTestedBuildLogic(): string {
  const root = projects.copy('nitpicker-build-logic-tests-');
  const tests = path.join(root, 'buildSrc/src/test/java');
  mkdirSync(tests, { recursive: true });
  writeFileSync(path.join(root, 'buildSrc/build.gradle'), TESTED_BUILD_LOGIC);
  writeFileSync(path.join(tests, 'ProbeTest.java'), 'public class ProbeTest {}\n');
  return root;
}

afterAll(() => {
  projects.remove();
});

describe.skipIf(!enabled)('a build whose buildSrc jar depends on its tests', () => {
  it('is checked by a quick run without running those tests', () => {
    const findings = collectJavaFindings(projectWithTestedBuildLogic(), {
      gradle,
      policy: { quick: true },
    });

    expect(findings.filter(({ classification }) => classification === 'tool-error')).toEqual([]);
    expect(findings.some(({ tool }) => tool === 'coupling')).toBe(true);
  }, 300_000);

  it('runs those tests in a full run', () => {
    expect(() =>
      collectJavaFindings(projectWithTestedBuildLogic(), { gradle, policy: {} }),
    ).toThrow('the build logic tests ran');
  }, 300_000);
});
