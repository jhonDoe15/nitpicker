import type { CheckExclusions, QualityCheck } from './typed/check-types.mts';
import { MINUTE_MS, vitestVersion } from './constants.mts';
import { TEST_RUNNER_CONFIGURATION_FILES } from './policy-files.mts';

export function testConsoleCheckFor(exclusions: CheckExclusions): QualityCheck {
  return {
    name: 'test-console',
    kind: 'test-console',
    version: vitestVersion,
    exclusions: exclusions.general,
    dependencies: ['coverage'],
    shardWeight: 1,
    timeoutMs: MINUTE_MS,
    configurationFiles: [
      ...TEST_RUNNER_CONFIGURATION_FILES,
      'languages/typescript/adapters/quality-areas/reporting/test-report.mjs',
      'languages/typescript/adapters/quality-areas/runners/console/test-console.mjs',
      'languages/typescript/adapters/quality-areas/runners/tests.mjs',
      'languages/typescript/adapters/quality-areas/runners/tool-process/tooling.mjs',
      'languages/typescript/adapters/test-runners/test-console-run.mjs',
      'languages/typescript/adapters/test-runners/v8-coverage/loaded-sources.cjs',
      'languages/typescript/adapters/patterns/node-patterns.cjs',
      'languages/typescript/preset/head-policy.mjs',
      'languages/typescript/preset/test-console/console-report.mjs',
      'languages/typescript/preset/test-console/runners/jest-reporter.config.mjs',
      'languages/typescript/preset/test-console/runners/jest-reporter.mjs',
      'languages/typescript/preset/test-console/runners/mocha-capture.config.mjs',
      'languages/typescript/preset/test-console/runners/mocha-capture.mjs',
      'languages/typescript/preset/test-console/vitest-reporter.config.mjs',
      'shared/paths/glob.mjs',
      'shared/policy.mjs',
      'shared/rules/finding-parts.mjs',
      'shared/rules/exceptions.mjs',
      'shared/rules/console/ansi.mjs',
      'shared/rules/console/console-findings.mjs',
      'shared/rules/console/console-messages.mjs',
    ],
  };
}
