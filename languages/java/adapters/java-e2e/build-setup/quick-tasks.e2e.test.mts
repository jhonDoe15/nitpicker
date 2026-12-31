import { spawnSync } from 'node:child_process';
import { describe, expect, it } from 'vitest';
import { temporaryProjectMaker } from '../../../../../core/test-support/temporary-roots.mts';
import { byText } from '../../../../../shared/text-order/by-text.mts';
import { INIT_SCRIPT } from '../../../catalog/java-build.mts';
import { GRADLE_STEP_TIMEOUT_MS } from '../../test-support/gradle-e2e.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const TEST_TIMEOUT_MS = 180_000;
const TEST_WORK = /^(?<task>nitpickerArchunit\w*|\w*[Jj]acoco\w*|nitpickerPit\w*)(?= - |$)/u;
const project = temporaryProjectMaker('nitpicker-quick-tasks-');

const ARCHUNIT = ['nitpickerArchunit', 'nitpickerArchunitContractTest'];
const COVERAGE = [
  'jacocoTestCoverageVerification',
  'jacocoTestReport',
  'nitpickerJacoco',
  'nitpickerJacocoEmptyData',
];
const MUTATION = ['nitpickerPit', 'nitpickerPitContractTest', 'nitpickerPitTest'];

function build(): string {
  return project({
    'settings.gradle': '',
    'build.gradle': `plugins { id 'java' }
repositories { mavenCentral() }
def contractTest = tasks.register('contractTest', Test) {
    testClassesDirs = sourceSets.test.output.classesDirs
    classpath = sourceSets.test.runtimeClasspath
}
tasks.named('check') { dependsOn contractTest }
`,
    'src/main/java/demo/App.java': 'package demo;\n\nclass App {}\n',
  });
}

function registeredTestWork(root: string, properties: readonly string[]): string[] {
  const { status, stdout, stderr } = spawnSync(
    gradle,
    ['--console=plain', '-q', '-I', INIT_SCRIPT, ...properties, 'tasks', '--all'],
    { cwd: root, encoding: 'utf8', timeout: GRADLE_STEP_TIMEOUT_MS },
  );
  expect(status, `${stdout}\n${stderr}`).toBe(0);
  return stdout
    .split('\n')
    .flatMap((line) => TEST_WORK.exec(line)?.groups?.['task'] ?? [])
    .toSorted(byText);
}

describe.skipIf(!enabled)('the test work the init script sets up', () => {
  it(
    'is only the ArchUnit tasks in a quick run',
    () => {
      expect(registeredTestWork(build(), ['-Pnitpicker.quick=true'])).toEqual(ARCHUNIT);
    },
    TEST_TIMEOUT_MS,
  );

  it(
    'has coverage and mutation testing too in a full run, and only coverage with mutation testing off',
    () => {
      const root = build();

      expect(registeredTestWork(root, [])).toEqual(
        [...ARCHUNIT, ...COVERAGE, ...MUTATION].toSorted(byText),
      );
      expect(registeredTestWork(root, ['-Pnitpicker.mutation=off'])).toEqual(
        [...ARCHUNIT, ...COVERAGE].toSorted(byText),
      );
    },
    TEST_TIMEOUT_MS,
  );
});
