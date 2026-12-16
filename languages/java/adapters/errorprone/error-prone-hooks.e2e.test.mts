import { spawnSync, type SpawnSyncReturns } from 'node:child_process';
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { INIT_SCRIPT } from '../../catalog/java-build.mts';
import { GRADLE_STEP_TIMEOUT_MS } from '../test-support/gradle-e2e.mts';
import { JOBS } from './test-support/jobs-sources.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';

// A build that orders a task of its own before nitpickerErrorProne, or leaves Error Prone out. writeBroken
// adds a source after the regular compile, so only a compile that reads the sources after it sees that file.
const HOOKED_BY_THE_BUILD = `plugins { id 'java' }
repositories { mavenCentral() }
def off = project.hasProperty('errorProneOff')
tasks.register('writeBroken') {
    mustRunAfter 'classes'
    onlyIf { !off }
    doLast { file('src/main/java/demo/Broken.java').text = 'package demo; class Broken { int x = "s"; }' }
}
tasks.register('afterErrorProne') { dependsOn 'nitpickerErrorProne' }
tasks.named('nitpickerErrorProne') {
    dependsOn 'writeBroken'
    enabled = !off
}
`;

const projects: string[] = [];

function hookedProject(): string {
  const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-errorprone-hooks-e2e-')));
  projects.push(root);
  const files = {
    'settings.gradle': "rootProject.name = 'jobs'\n",
    'build.gradle': HOOKED_BY_THE_BUILD,
    'src/main/java/demo/Jobs.java': JOBS,
  };
  for (const [file, content] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
    writeFileSync(path.join(root, file), content);
  }
  return root;
}

function runGradle(root: string, ...tasks: readonly string[]): SpawnSyncReturns<string> {
  return spawnSync(
    gradle,
    ['--console=plain', '--quiet', '--no-configuration-cache', '-I', INIT_SCRIPT, ...tasks],
    { cwd: root, encoding: 'utf8', timeout: GRADLE_STEP_TIMEOUT_MS },
  );
}

describe.skipIf(!enabled)('a build that hooks nitpickerErrorProne', () => {
  afterAll(() => {
    for (const directory of projects.splice(0)) rmSync(directory, { recursive: true, force: true });
  });

  it('runs the engine step after what the build orders before nitpickerErrorProne, and never without it', () => {
    const hooked = hookedProject();
    const reports = path.join(hooked, 'build/nitpicker');
    const engineRan = (): boolean => existsSync(path.join(reports, 'errorprone'));
    const excluded = runGradle(hooked, 'afterErrorProne', '-x', 'nitpickerErrorProne');
    const excludedRan = engineRan();
    const off = runGradle(hooked, 'nitpickerErrorProne', '-PerrorProneOff');
    const offRan = engineRan();
    const ordered = runGradle(hooked, 'nitpickerErrorProne');

    expect([excluded.status, excludedRan, off.status, offRan, ordered.status]).toEqual([
      0,
      false,
      0,
      false,
      0,
    ]);
    expect(readFileSync(path.join(reports, 'errorprone-skipped.txt'), 'utf8')).toBe(
      'Error Prone could not compile the sources the build compiled itself, so its checks did not run: ' +
        'src/main/java/demo/Broken.java:1: incompatible types: java.lang.String cannot be converted to int\n',
    );
  }, 180_000);
});
