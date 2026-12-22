import { existsSync, readFileSync, rmSync } from 'node:fs';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { skipWithoutEngine } from '../java-e2e/errorprone-start/engine-required.mts';
import { runInitScriptGradleWith, writeJobsProject } from './test-support/jobs-project.mts';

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

// A build that skips the engine step, the task an onlyIf that changes what Error Prone compiles goes on.
const ENGINE_SKIPPED_BY_THE_BUILD = `plugins { id 'java' }
repositories { mavenCentral() }
tasks.named('nitpickerErrorProneEngine') { onlyIf { false } }
`;

const projects: string[] = [];

function hookedProject(build = HOOKED_BY_THE_BUILD): string {
  const root = writeJobsProject('nitpicker-errorprone-hooks-e2e-', { 'build.gradle': build });
  projects.push(root);
  return root;
}

describe.skipIf(!enabled)('a build that hooks nitpickerErrorProne', () => {
  afterAll(() => {
    for (const directory of projects.splice(0)) rmSync(directory, { recursive: true, force: true });
  });

  const engineOff = { ...process.env, NITPICKER_ENGINE: 'off' };

  function orderedRuns(environment: NodeJS.ProcessEnv): { reports: string; statuses: unknown[] } {
    const hooked = hookedProject();
    const reports = path.join(hooked, 'build/nitpicker');
    const engineRan = (): boolean => existsSync(path.join(reports, 'errorprone'));
    const run = (...tasks: string[]) =>
      runInitScriptGradleWith(environment, gradle, hooked, ...tasks);
    const excluded = run('afterErrorProne', '-x', 'nitpickerErrorProne');
    const excludedRan = engineRan();
    const off = run('nitpickerErrorProne', '-PerrorProneOff');
    const offRan = engineRan();
    const ordered = run('nitpickerErrorProne');
    return {
      reports,
      statuses: [excluded.status, excludedRan, off.status, offRan, ordered.status],
    };
  }

  it('runs the engine step after what the build orders before nitpickerErrorProne, and never without it', () => {
    const { reports, statuses } = orderedRuns(engineOff);

    expect(statuses).toEqual([0, false, 0, false, 0]);
    expect(readFileSync(path.join(reports, 'errorprone-skipped.txt'), 'utf8')).toBe(
      'Error Prone could not compile the sources the build compiled itself, so its checks did not run: ' +
        'src/main/java/demo/Broken.java:1: incompatible types: java.lang.String cannot be converted to int\n',
    );
  }, 180_000);

  it('gives the engine the sources the build wrote before nitpickerErrorProne', (context) => {
    skipWithoutEngine(context, process.env);
    const environment = process.env;
    const { reports, statuses } = orderedRuns(environment);
    const sources = readFileSync(
      path.join(reports, 'errorprone/main.args.engine-sources.txt'),
      'utf8',
    );

    expect(statuses).toEqual([0, false, 0, false, 0]);
    expect(
      sources
        .split(/\r\n|\r|\n/u)
        .filter((file) => file !== '')
        .map((file) => path.basename(file))
        .toSorted(),
    ).toEqual(['Broken.java', 'Jobs.java']);
  }, 180_000);

  it('keeps the build going with an empty report when the build skips the engine step', () => {
    const skipped = hookedProject(ENGINE_SKIPPED_BY_THE_BUILD);
    const reports = path.join(skipped, 'build/nitpicker');
    const result = runInitScriptGradleWith(process.env, gradle, skipped, 'nitpickerErrorProne');
    const reportFiles = ['errorprone.json', 'errorprone-skipped.txt', 'errorprone-engine.json'].map(
      (file) =>
        existsSync(path.join(reports, file)) && readFileSync(path.join(reports, file), 'utf8'),
    );

    expect([result.status, ...reportFiles], result.stderr).toEqual([0, '[]\n', false, false]);
  }, 180_000);
});
