import { cpSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { gradle, kotlinE2eEnabled, kotlinPolicy } from '../__tests__/kotlin-e2e-project.mts';
import { collectJavaFindings } from '../test-support/views/kotlin-e2e-views.mts';
import type { Finding } from '../../../../../shared/values/findings.mts';
import { loadLanguages } from '../../../../../core/languages/language-table.mts';

await loadLanguages(['java']);

const fixture = path.resolve(import.meta.dirname, '../../fixtures/kotlin-android-project');
const androidSdk = process.env['ANDROID_HOME'] ?? process.env['ANDROID_SDK_ROOT'];

describe.skipIf(!kotlinE2eEnabled)('a Gradle build with an Android library in Kotlin', () => {
  let root: string;
  let findings: Finding[];

  beforeAll(() => {
    if (androidSdk === undefined) {
      throw new Error('the Android e2e needs an Android SDK: set ANDROID_HOME or ANDROID_SDK_ROOT');
    }
    root = mkdtempSync(path.join(tmpdir(), 'nitpicker-kotlin-android-'));
    cpSync(fixture, root, { recursive: true });
    findings = collectJavaFindings(root, { gradle, policy: kotlinPolicy });
  });

  afterAll(() => {
    if (typeof root === 'string') {
      rmSync(root, { recursive: true, force: true });
    }
  });

  it('runs the review rules on the main and unit test sources', () => {
    expect(
      findings
        .filter(({ classification }) => classification === 'enforceable')
        .map(({ rule, path: file }) => `${rule} ${file}`)
        .toSorted(),
    ).toEqual([
      'DisabledTest lib/src/test/kotlin/demo/lib/PricesTest.kt',
      'StaticForwardingWrapper lib/src/main/kotlin/demo/lib/Prices.kt',
    ]);
  });

  it('reports no tool error', () => {
    expect(findings.filter(({ classification }) => classification === 'tool-error')).toEqual([]);
  });
});
