import { spawnSync } from 'node:child_process';
import { cpSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { INIT_SCRIPT } from '../../catalog/java-build.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const FIXTURE = path.join(import.meta.dirname, '../../adapters/fixtures/guards-compile-modes');

function build(folder: string, checkout: string, args: readonly string[]): string {
  const projectRoot = path.join(folder, checkout);
  cpSync(FIXTURE, projectRoot, { recursive: true });
  const result = spawnSync(
    gradle,
    [
      '--console=plain',
      '--no-configuration-cache',
      '--build-cache',
      '-I',
      path.join(folder, 'cache.gradle'),
      ...args,
    ],
    { cwd: projectRoot, encoding: 'utf8', timeout: 90_000 },
  );
  expect(result.status, result.stderr).toBe(0);
  return result.stdout;
}

describe.skipIf(!enabled)("the project's own compile", () => {
  let folder: string;

  beforeAll(() => {
    folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-project-compile-'));
    const cache = JSON.stringify(path.join(folder, 'cache'));
    writeFileSync(
      path.join(folder, 'cache.gradle'),
      `gradle.settingsEvaluated { it.buildCache.local.directory = new File(${cache}) }\n`,
    );
  });

  afterAll(() => {
    rmSync(folder, { recursive: true, force: true });
  });

  it('is taken from the build cache that the project filled without nitpicker', () => {
    const compiles = ['compileJava', 'compileTestJava'].map((task) => `> Task :silenced:${task}`);
    const own = build(folder, 'own', [':silenced:testClasses']).split('\n');
    const checked = build(folder, 'checked', ['-I', INIT_SCRIPT, ':silenced:nitpickerLint']);

    const fromCache = compiles.map((task) => `${task} FROM-CACHE`);
    const reused = checked.split('\n');

    expect(compiles.filter((line) => !own.includes(line))).toEqual([]);
    expect(fromCache.filter((line) => !reused.includes(line))).toEqual([]);
  }, 180_000);
});
