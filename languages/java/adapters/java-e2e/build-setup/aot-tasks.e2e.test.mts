import { spawnSync } from 'node:child_process';
import { describe, expect, it } from 'vitest';
import { temporaryProjectMaker } from '../../../../../core/test-support/temporary-roots.mts';
import { INIT_SCRIPT } from '../../../catalog/java-build.mts';
import { GRADLE_STEP_TIMEOUT_MS } from '../../test-support/gradle-e2e.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const TEST_TIMEOUT_MS = 180_000;
const project = temporaryProjectMaker('nitpicker-aot-tasks-');

const AOT_TASK = `package org.springframework.boot.gradle.tasks.aot;

public abstract class ProcessAot extends org.gradle.api.DefaultTask {
    @org.gradle.api.tasks.TaskAction
    public void run() {
        System.out.println("processed");
    }
}
`;

function processesAot(testSettings = ''): boolean {
  const root = project({
    'settings.gradle': '',
    'build.gradle': `plugins { id 'java' }
tasks.register('processAot', org.springframework.boot.gradle.tasks.aot.ProcessAot)
tasks.register('plainTask') { doLast { println 'the other task ran' } }
${testSettings}
`,
    'buildSrc/src/main/java/org/springframework/boot/gradle/tasks/aot/ProcessAot.java': AOT_TASK,
  });
  const { status, stdout, stderr } = spawnSync(
    gradle,
    ['--console=plain', '-I', INIT_SCRIPT, '-Pnitpicker.quick=true', 'processAot', 'plainTask'],
    { cwd: root, encoding: 'utf8', timeout: GRADLE_STEP_TIMEOUT_MS },
  );
  expect(status, `${stdout}\n${stderr}`).toBe(0);
  expect(stdout).toContain('the other task ran');
  return stdout.includes('processed');
}

describe.skipIf(!enabled)("Spring Boot's AOT tasks", () => {
  it(
    'are skipped in a build that never runs in AOT mode',
    () => {
      expect(processesAot()).toBe(false);
    },
    TEST_TIMEOUT_MS,
  );

  it(
    'run when a test task turns AOT mode on',
    () => {
      expect(processesAot("test { jvmArgs '-Dspring.aot.' + 'enabled=true' }")).toBe(true);
    },
    TEST_TIMEOUT_MS,
  );
});
