import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { readLayout } from '../head-policy.mts';

const {
  sourceGlobs,
  testGlobs,
  runtimeExcludedGlobs,
  testRoots,
  sourceRoots,
  sourceTestDirectoryGlobs,
  testSupportGlobs,
} = readLayout();

export default {
  mutate: [
    ...sourceGlobs,
    ...runtimeExcludedGlobs.map((glob) => `!${glob}`),
    ...sourceTestDirectoryGlobs.map((glob) => `!${glob}`),
    ...testSupportGlobs.map((glob) => `!${glob}`),
    ...testGlobs.map((glob) => `!${glob}`),
  ],
  plugins: [fileURLToPath(import.meta.resolve('@stryker-mutator/vitest-runner'))],
  testRunner: 'vitest',
  checkers: [],
  tsconfigFile: 'tsconfig.stryker.json',
  disableTypeChecks: false,
  coverageAnalysis: 'perTest',
  vitest: {
    configFile: 'vitest.quality.config.ts',
    related: false,
  },
  reporters: ['clear-text', 'progress', 'json'],
  jsonReporter: {
    fileName: 'reports/quality/mutation/mutation.json',
  },
  thresholds: {
    break: 0,
  },
  ignorePatterns: [
    ...sourceRoots.map((root) => path.posix.join(root, 'dist')),
    ...testRoots.map((root) => path.posix.join(root, 'integration')),
    '/reports/quality',
    '.nitpicker-*',
    '!.nitpicker-diff-stryker.*',
    '!.nitpicker-diff-tsconfig.stryker.json',
  ],
};
