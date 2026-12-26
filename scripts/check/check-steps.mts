import { ENGINE_WARNINGS_CHECK } from './engine-warnings.mts';

export const TEST_RESULTS = 'reports/test-results';

export function recordedResults(directory: string): string[] {
  return [
    '--coverage',
    '--coverage.reporter=json',
    `--coverage.reportsDirectory=${directory}`,
    '--reporter=default',
    '--reporter=json',
    `--outputFile.json=${directory}/test-report.json`,
  ];
}

export type CheckStep = {
  readonly name: string;
  readonly args: readonly string[];
  readonly environment: NodeJS.ProcessEnv;
};

export function checkSteps(
  testArguments: readonly string[],
  environment: NodeJS.ProcessEnv,
): CheckStep[] {
  const whole = testArguments.length === 0;
  return [
    ...(whole ? [{ name: 'engine-warnings', args: ENGINE_WARNINGS_CHECK, environment }] : []),
    {
      name: 'tests',
      args: [
        'node_modules/vitest/vitest.mjs',
        'run',
        '--config',
        'vitest.config.mts',
        ...(whole ? recordedResults(TEST_RESULTS) : testArguments),
      ],
      environment,
    },
    {
      name: 'self-gate',
      args: ['core/cli.mts', ...(whole ? [] : ['--quick'])],
      environment: whole ? { ...environment, NITPICKER_TEST_RESULTS: TEST_RESULTS } : environment,
    },
  ];
}
