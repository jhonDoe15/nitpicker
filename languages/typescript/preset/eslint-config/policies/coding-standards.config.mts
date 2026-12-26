import { linterConfigs } from '../typed/config-types.mts';
import { scriptTolerantParser } from '../../syntax/diagnostics/script-parser.mts';
import { errorWrappingPolicy } from './error-wrapping-policy.mts';
import { applyMatchingRuleExceptions } from '../exceptions.mts';
import { readHeadPolicy, readLayout } from '../../head-policy.mts';
import { tseslint } from '../registry/policy-plugins.mts';
import { nitpickerRules } from '../../eslint-plugin/index.mts';

export function codingStandardsConfig(): ReturnType<typeof linterConfigs> {
  const { sourceGlobs, testGlobs, lintIgnoredGlobs, unitTestGlobs } = readLayout();

  const config = linterConfigs([
    { ignores: lintIgnoredGlobs },
    {
      files: [...sourceGlobs, ...testGlobs],
      languageOptions: { parser: scriptTolerantParser },
      linterOptions: { noInlineConfig: true },
      plugins: { nitpicker: nitpickerRules, '@typescript-eslint': tseslint.plugin },
      rules: {
        'nitpicker/no-wait-for-with-fake-timers': 'error',
        'nitpicker/no-internal-module-mocks': 'error',
        'nitpicker/preserve-error-cause': ['error', errorWrappingPolicy],
      },
    },
    {
      files: unitTestGlobs,
      rules: { 'nitpicker/no-external-executables-in-unit-tests': 'error' },
    },
    {
      files: sourceGlobs,
      ignores: ['**/__tests__/**', '**/*.test.ts', '**/*.spec.ts'],
      rules: {
        'nitpicker/structured-catch-logging': 'error',
      },
    },
  ]);

  return applyMatchingRuleExceptions(config, readHeadPolicy().exceptions);
}

export default codingStandardsConfig();
