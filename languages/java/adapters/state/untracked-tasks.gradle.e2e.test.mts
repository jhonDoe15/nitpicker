import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { GRADLE_DIRECTORY } from '../../catalog/java-build.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const SCRIPT = path.join(GRADLE_DIRECTORY, 'state', 'untracked-tasks.gradle');
const BUILD = `apply plugin: 'java'
['nitpickerProbe', 'ownProbe'].each { name ->
    tasks.register(name) {
        inputs.file('input.txt')
        outputs.file(layout.buildDirectory.file(name + '.txt'))
        doLast { outputs.files.singleFile.text = 'done' }
    }
}
tasks.register('nitpickerCompile', JavaCompile) {
    source = fileTree('src')
    classpath = files()
    destinationDirectory = layout.buildDirectory.dir('probe-classes')
}
`;

describe.skipIf(!enabled)('the state Gradle keeps for the tasks nitpicker adds', () => {
  const work = mkdtempSync(path.join(tmpdir(), 'nitpicker-state-'));

  afterAll(() => {
    rmSync(work, { recursive: true, force: true });
  });

  function secondRun(checkout: string): string[] {
    const project = path.join(work, checkout);
    mkdirSync(path.join(project, 'src'), { recursive: true });
    writeFileSync(path.join(project, 'settings.gradle'), "rootProject.name = 'probe'\n");
    writeFileSync(path.join(project, 'build.gradle'), BUILD);
    writeFileSync(path.join(project, 'input.txt'), 'same\n');
    writeFileSync(path.join(project, 'src', 'Probe.java'), 'class Probe {}\n');
    const tasks = ['nitpickerProbe', 'ownProbe', 'nitpickerCompile'];
    const run = () =>
      spawnSync(gradle, ['--console=plain', '--init-script', SCRIPT, ...tasks], {
        cwd: project,
        encoding: 'utf8',
        timeout: 180_000,
      });
    expect(run().status).toBe(0);
    const again = run();
    expect(again.status, again.stderr).toBe(0);
    return again.stdout.split('\n').filter((line) => line.endsWith('UP-TO-DATE'));
  }

  it('is dropped in a temporary checkout, but not for compilation or the build itself', () => {
    expect(secondRun('nitpicker-diff-a1/head')).toEqual([
      '> Task :ownProbe UP-TO-DATE',
      '> Task :nitpickerCompile UP-TO-DATE',
    ]);
  }, 400_000);

  it('is kept in any other checkout', () => {
    expect(secondRun('plain')).toEqual([
      '> Task :nitpickerProbe UP-TO-DATE',
      '> Task :ownProbe UP-TO-DATE',
      '> Task :nitpickerCompile UP-TO-DATE',
    ]);
  }, 400_000);
});
