import {
  type LoadReport,
  QUALITY_AREA_REPORTS,
  QUALITY_AREA_RUNNERS,
} from './quality-areas/registry.mts';
import { readLayout } from '../preset/head-policy.mts';
import type {
  AreaReport,
  AreaResult,
  QualityAreaOptions,
  TextOutput,
} from './quality-areas/typed/area-types.mts';
import { parseArguments } from './quality-areas/arguments.mts';
import {
  type AdapterOutput,
  NOTHING_FOUND,
  writeAdapterReport,
  writeAdapterText,
} from './typed/output/adapter-output.mts';
import { isInvokedModule } from './typed/output/invoked-module.mts';
import { applyAreaExceptions } from './exceptions/area-exceptions.mts';
import {
  BASE_TEST_RESULTS_VARIABLE,
  TEST_RESULTS_VARIABLE,
} from './quality-areas/runners/prepared/results-variables.mts';

const FAILURE_PREFIX = 'Quality area adapter failed';
const STDERR_OUTPUT: TextOutput = {
  write(text: string): void {
    process.stderr.write(text);
  },
};

async function hasTests(options: QualityAreaOptions, files: readonly string[]): Promise<boolean> {
  const { hasProjectTests } = await import('./test-runners/selection/project-test-files.mts');
  return hasProjectTests(options, readLayout(), files);
}

async function hasNothingToAnalyze(options: QualityAreaOptions): Promise<boolean> {
  const layout = readLayout();
  const files = layout.projectCodeFiles(options.projectRoot);
  return (
    files.length === 0 ||
    (['coupling', 'crap', 'mutation'].includes(options.kind) && !files.some(layout.isSourceFile)) ||
    (options.kind === 'test-runtime' && !files.some(layout.isRunnableTestFile)) ||
    (['coverage', 'test-console', 'mutation'].includes(options.kind) &&
      !(await hasTests(options, files)))
  );
}

async function areaResult(options: QualityAreaOptions): Promise<AreaResult> {
  const load = QUALITY_AREA_RUNNERS.get(options.kind);
  if (load === undefined) {
    throw new Error(`Unsupported quality area: ${options.kind}`);
  }
  if (
    options.kind !== 'policy-tests' &&
    options.kind !== 'custom-rules' &&
    (await hasNothingToAnalyze(options))
  ) {
    return [];
  }
  const run = await load();
  return run(options, STDERR_OUTPUT);
}

export async function runQualityAreaReport(options: QualityAreaOptions): Promise<AreaReport> {
  const result = await areaResult(options);
  return Array.isArray(result)
    ? { findings: applyAreaExceptions(result) }
    : { ...result, findings: applyAreaExceptions(result.findings) };
}

async function engineReport(options: QualityAreaOptions, load: LoadReport): Promise<string> {
  const nothing = await hasNothingToAnalyze(options);
  return nothing ? NOTHING_FOUND : (await load())(options);
}

export function hostedRun(
  args: readonly string[],
  output: AdapterOutput,
  environment: NodeJS.ProcessEnv,
): Promise<number> {
  const load = QUALITY_AREA_REPORTS.get(args[args.indexOf('--kind') + 1] ?? '');
  if (load !== undefined) {
    return writeAdapterText(
      FAILURE_PREFIX,
      () => engineReport(parseArguments(args, environment), load),
      output,
    );
  }
  return writeAdapterReport(
    { failurePrefix: FAILURE_PREFIX, args },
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
