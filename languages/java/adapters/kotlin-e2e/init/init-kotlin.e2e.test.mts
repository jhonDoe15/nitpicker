import { rmSync } from 'node:fs';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import {
  copyFixtureRepository,
  runInitThenAll,
} from '../../../../../core/init/test-support/init-then-all.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { loadLanguages } from '../../../../../core/languages/language-table.mts';

await loadLanguages(['java']);

const enabled = process.env['NITPICKER_KOTLIN_E2E'] === '1';
const FIXTURE = path.resolve(import.meta.dirname, '../../fixtures/kotlin-project');
const roots: string[] = [];

describe.skipIf(!enabled)('nitpicker init then --all on a Kotlin project', () => {
  afterAll(() => {
    for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
  });

  it('runs a Gradle project without a setup error', async () => {
    const root = copyFixtureRepository({
      fixtureRoot: FIXTURE,
      prefix: 'nitpicker-init-kotlin-',
      ignored: ['/build/', '/.gradle/', '/.kotlin/', '/reports/'],
    });
    roots.push(root);
    const result = await runInitThenAll(root);

    expect(result.init.exitCode, result.init.text).toBe(0);
    expect(result.init.text.split('\n').slice(0, 6)).toEqual([
      'nitpicker init: Kotlin, Gradle (preset "kotlin")',
      'There is no gradlew, so nitpicker runs gradle from the PATH. Install it, or add the wrapper.',
      '',
      'Needs Java 21 or newer. nitpicker adds its own analysis tools to the build.',
      '',
      'created nitpicker.config.json',
    ]);
    expect(result.config).toBe('{ "preset": "kotlin" }\n');
    expect(result.all.exitCode, result.all.text).not.toBe(2);
    expect(result.toolErrors).toEqual([]);
    expect(fieldOf(result.summary, 'overallStatus')).not.toBe('tool-error');
  });
});
