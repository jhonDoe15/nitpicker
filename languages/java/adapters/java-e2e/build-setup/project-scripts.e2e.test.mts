import { spawnSync } from 'node:child_process';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryProjectMaker } from '../../../../../core/test-support/temporary-roots.mts';
import { byText } from '../../../../../shared/text-order/by-text.mts';
import { GRADLE_DIRECTORY } from '../../../catalog/java-build.mts';
import { GRADLE_STEP_TIMEOUT_MS } from '../../test-support/gradle-e2e.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const TEST_TIMEOUT_MS = 180_000;
const LOADER = path.join(GRADLE_DIRECTORY, 'state', 'project-scripts.gradle');
const project = temporaryProjectMaker('nitpicker-project-scripts-');

const SCRIPT = `println 'loaded'
gradle.ext.nitpickerProjectScript = { Project project ->
    def own = "configured \${path} in \${projectDir.name}"
    tasks.register('probe') { doLast { println own } }
}
`;

function probeOutput(): string[] {
  const root = project({
    'settings.gradle': `rootProject.name = 'whole'
include 'one', 'two'
gradle.beforeProject {
    gradle.ext.nitpickerConfigure.call(it, gradle.startParameter.projectProperties.script)
}
`,
    'one/build.gradle': '',
    'two/build.gradle': '',
    'script.gradle': SCRIPT,
  });
  const script = path.relative(GRADLE_DIRECTORY, path.join(root, 'script.gradle'));
  const { status, stdout, stderr } = spawnSync(
    gradle,
    ['--console=plain', '-q', '-I', LOADER, `-Pscript=${script}`, 'one:probe', 'two:probe'],
    { cwd: root, encoding: 'utf8', timeout: GRADLE_STEP_TIMEOUT_MS },
  );
  expect(status, `${stdout}\n${stderr}`).toBe(0);
  return stdout.trim().split('\n').toSorted(byText);
}

describe.skipIf(!enabled)('the scripts nitpicker runs for each project of a build', () => {
  it(
    'are loaded once and act on the project they are called for',
    () => {
      expect(probeOutput()).toEqual(['configured :one in one', 'configured :two in two', 'loaded']);
    },
    TEST_TIMEOUT_MS,
  );
});
