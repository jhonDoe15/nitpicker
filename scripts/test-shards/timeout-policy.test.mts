import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { isIntegrationTestFor } from '../../languages/typescript/preset/layout/end-to-end-tests.mts';
import {
  INTEGRATION_HOOK_TIMEOUT_MS,
  INTEGRATION_TEST_TIMEOUT_MS,
  TEST_TIMEOUT_CEILING_MS,
  resolveTestTimeouts,
} from '../../shared/test-timeouts/resolve.mts';
import { fieldsOf, listOf } from '../json/fields.mts';
import { readDurations } from './sequencer.mts';

const config: unknown = JSON.parse(
  readFileSync(new URL('../../nitpicker.config.json', import.meta.url), 'utf8'),
);

const FIX_SUITE = 'languages/java/adapters/java-e2e/fix/';
const FIX_SUITE_LIMITS = {
  language: 'java',
  project: 'java-fix-e2e',
  testTimeoutMs: INTEGRATION_HOOK_TIMEOUT_MS,
  testDeclarationCeilingMs: INTEGRATION_HOOK_TIMEOUT_MS,
  hookTimeoutMs: INTEGRATION_HOOK_TIMEOUT_MS,
  hookDeclarationCeilingMs: INTEGRATION_HOOK_TIMEOUT_MS,
};
// One file runs a single long test (~227 s in CI), so it gets the hook deadline as its test
// deadline; its declaration ceilings stay at the integration default.
const KOTLIN_REVIEW_FILE =
  'languages/java/adapters/kotlin-e2e/review-rules/kotlin-preset-review-rules-findings.e2e.test.mts';
const KOTLIN_REVIEW_LIMITS = {
  language: 'kotlin',
  project: 'kotlin-review-e2e',
  testTimeoutMs: INTEGRATION_HOOK_TIMEOUT_MS,
  testDeclarationCeilingMs: INTEGRATION_TEST_TIMEOUT_MS,
  hookTimeoutMs: INTEGRATION_HOOK_TIMEOUT_MS,
  hookDeclarationCeilingMs: INTEGRATION_HOOK_TIMEOUT_MS,
};

function expectedLimitsOf(file: string): object {
  if (file.startsWith(FIX_SUITE)) return FIX_SUITE_LIMITS;
  if (file === KOTLIN_REVIEW_FILE) return KOTLIN_REVIEW_LIMITS;
  return {
    language: 'typescript',
    testTimeoutMs: INTEGRATION_TEST_TIMEOUT_MS,
    testDeclarationCeilingMs: INTEGRATION_TEST_TIMEOUT_MS,
    hookTimeoutMs: INTEGRATION_HOOK_TIMEOUT_MS,
    hookDeclarationCeilingMs: INTEGRATION_HOOK_TIMEOUT_MS,
  };
}

describe('repository JVM suite deadlines', () => {
  it.each(['java', 'kotlin'])(
    'keeps every %s E2E file under its finite named-suite budget',
    (language) => {
      const files = [
        ...readDurations(fileURLToPath(new URL(`./${language}-e2e.json`, import.meta.url))).keys(),
      ];
      expect(files[0]?.endsWith('.test.mts')).toBe(true);
      const policy = fieldsOf(config) ?? {};
      expect(
        files.map((file): unknown => {
          const integration = isIntegrationTestFor(file, policy);
          return resolveTestTimeouts(policy, { file, integration });
        }),
      ).toEqual(files.map(expectedLimitsOf));
    },
  );
  it('keeps ordinary checks strict without turning the JVM rule off', () => {
    const unit = { file: 'core/cli.test.mjs', integration: false };
    expect(resolveTestTimeouts(fieldsOf(config), unit)).toEqual({
      language: 'typescript',
      testTimeoutMs: 30_000,
      hookTimeoutMs: 30_000,
      testDeclarationCeilingMs: TEST_TIMEOUT_CEILING_MS,
      hookDeclarationCeilingMs: TEST_TIMEOUT_CEILING_MS,
    });
    expect(
      listOf(fieldsOf(config)?.['exceptions'])
        .map((exception) => fieldsOf(exception) ?? {})
        .filter(
          ({ rule, paths }) =>
            rule === 'nitpicker/no-raised-test-timeout' &&
            listOf(paths).some(
              (file) => typeof file === 'string' && file.startsWith('languages/java/'),
            ),
        ),
    ).toEqual([]);
  });
});
