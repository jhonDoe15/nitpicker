import { QUALITY_AREA_RUNNERS } from './quality-areas/registry.mts';
import { readLayout } from './typed/head-policy.mts';
import type {
  AreaReport,
  AreaResult,
  QualityAreaOptions,
  TextOutput,
} from './quality-areas/typed/area-types.mts';
import { parseArguments } from './quality-areas/arguments.mts';
import { type AdapterOutput, writeAdapterReport } from './typed/output/adapter-output.mts';
import { isInvokedModule } from './typed/output/invoked-module.mts';
import { applyAreaExceptions } from './exceptions/area-exceptions.mts';
import { hasProjectTests } from './test-runners/selection/project-test-files.mts';
import type { Finding } from './static-checks/shared.mts';
import {
  BASE_TEST_RESULTS_VARIABLE,
  TEST_RESULTS_VARIABLE,
} from './quality-areas/runners/prepared/prepared-results.mts';

const STDERR_OUTPUT: TextOutput = {
  write(text: string): void {
    process.stderr.write(text);
  },
};

function hasNothingToAnalyze(options: QualityAreaOptions): boolean {
  const layout = readLayout();
  const files = layout.projectCodeFiles(options.projectRoot);
  return (
    files.length === 0 ||
    (['coupling', 'crap', 'mutation'].includes(options.kind) && !files.some(layout.isSourceFile)) ||
    (options.kind === 'test-runtime' && !files.some(layout.isRunnableTestFile)) ||
    (['coverage', 'test-console', 'mutation'].includes(options.kind) &&
      !hasProjectTests(options, layout, files))
  );
}

function areaResult(options: QualityAreaOptions): AreaResult | Promise<AreaResult> {
  const runner = QUALITY_AREA_RUNNERS.get(options.kind);
  if (runner === undefined) {
    throw new Error(`Unsupported quality area: ${options.kind}`);
  }
  if (
    options.kind !== 'policy-tests' &&
    options.kind !== 'custom-rules' &&
    hasNothingToAnalyze(options)
  ) {
    return [];
  }
  return runner(options, STDERR_OUTPUT);
}

export async function runQualityAreaReport(options: QualityAreaOptions): Promise<AreaReport> {
  const result = await areaResult(options);
  return Array.isArray(result)
    ? { findings: applyAreaExceptions(result) }
    : { ...result, findings: applyAreaExceptions(result.findings) };
}

export async function runQualityArea(options: QualityAreaOptions): Promise<readonly Finding[]> {
  return (await runQualityAreaReport(options)).findings;
}

export function hostedRun(
  args: readonly string[],
  output: AdapterOutput,
  environment: NodeJS.ProcessEnv,
): Promise<number> {
  return writeAdapterReport(
    { failurePrefix: 'Quality area adapter failed', args },
    () =>
      runQualityAreaReport({
        ...parseArguments(args, environment),
        keepCoverageReport: environment['NITPICKER_KEEP_COVERAGE_REPORT'],
        preparedTestResults: environment[TEST_RESULTS_VARIABLE],
        preparedBaseTestResults: environment[BASE_TEST_RESULTS_VARIABLE],
      }),
    output,
  );
}

if (isInvokedModule(import.meta.url)) {
  const exitCode = await hostedRun(process.argv.slice(2), process, process.env);
  if (exitCode !== 0) {
    process.exitCode = exitCode;
  }
}
