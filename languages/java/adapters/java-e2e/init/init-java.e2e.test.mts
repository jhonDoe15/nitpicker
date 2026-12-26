import { rmSync } from 'node:fs';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import {
  copyFixtureRepository,
  runInitThenAll,
} from '../../../../../core/init/test-support/init-then-all.mts';
import { loadLanguages } from '../../../../../core/languages/language-table.mts';

await loadLanguages(['java']);

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const adapters = path.resolve(import.meta.dirname, '../..');
const GRADLE_FIXTURE = path.join(adapters, 'fixtures/gradle-project');
const MAVEN_FIXTURE = path.resolve(adapters, '../maven/fixtures/failsafe');
const roots: string[] = [];

function setUp(fixtureRoot: string, prefix: string): ReturnType<typeof runInitThenAll> {
  const root = copyFixtureRepository({
    fixtureRoot,
    prefix,
    ignored: ['/build/', '/.gradle/', '/target/', '/reports/'],
  });
  roots.push(root);
  return runInitThenAll(root);
}

describe.skipIf(!enabled)('nitpicker init then --all on a Java project', () => {
  afterAll(() => {
    for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
  });

  it('runs a Gradle project without a setup error', async () => {
    const result = await setUp(GRADLE_FIXTURE, 'nitpicker-init-gradle-');

    expect(result.init.exitCode, result.init.text).toBe(0);
    expect(result.init.text.split('\n').slice(0, 6)).toEqual([
      'nitpicker init: Java, Gradle (preset "java")',
      'There is no gradlew, so nitpicker runs gradle from the PATH. Install it, or add the wrapper.',
      '',
      'Needs Java 21 or newer. nitpicker adds its own analysis tools to the build.',
      '',
      'created nitpicker.config.json',
    ]);
    expect(result.config).toBe('{ "preset": "java" }\n');
    expect(result.all.exitCode, result.all.text).not.toBe(2);
    expect(result.toolErrors).toEqual([]);
    expect(fieldOf(result.summary, 'overallStatus')).not.toBe('tool-error');
  });

  it('runs a Maven project without a setup error', async () => {
    const result = await setUp(MAVEN_FIXTURE, 'nitpicker-init-maven-');

    expect(result.init.exitCode, result.init.text).toBe(0);
    expect(result.init.text.split('\n').slice(0, 6)).toEqual([
      'nitpicker init: Java, Maven (preset "java")',
      'There is no mvnw, so nitpicker runs mvn from the PATH. Install it, or add the wrapper.',
      '',
      'Needs Java 21 or newer. nitpicker adds its own analysis tools to the build.',
      '',
      'created nitpicker.config.json',
    ]);
    expect(result.config).toBe('{ "preset": "java" }\n');
    expect(result.all.exitCode, result.all.text).not.toBe(2);
    expect(result.toolErrors).toEqual([]);
    expect(fieldOf(result.summary, 'overallStatus')).not.toBe('tool-error');
  });
});
