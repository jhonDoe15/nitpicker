import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { execute, failure } from '../execution/cargo-process.mts';
import { parseLibtestOutput, parseNextestJunit, type TestResult } from './test-results.mts';
import type { CargoWorkspace, ProcessResult, RustContext } from '../rust-types.mts';

/** One run of the project's tests under coverage, and the coverage report it left. */
export type TestRun = {
  readonly runner: 'nextest' | 'cargo test';
  readonly tests: readonly TestResult[];
  readonly built: boolean;
  readonly branchCoverage: boolean;
  readonly coverage?: string | undefined;
};

const TEST_RULE = 'cargo-llvm-cov-failed';
const PROFILE = 'default-nitpicker';
const JUNIT_FILE = 'nextest-junit.xml';
const TOOL_CONFIG_FILE = 'nitpicker-nextest.toml';
const COVERAGE_FILE = 'coverage.json';
const COMPILE_FAILED = /error: could not compile/u;
const NIGHTLY = /-nightly\b|\bnightly\b/u;

function succeeded(result: ProcessResult): boolean {
  return result.error === undefined && result.status === 0;
}

function hasNextest(context: RustContext): boolean {
  return succeeded(execute(context, ['cargo', 'nextest', '--version']));
}

/** Branch coverage needs a nightly toolchain today; on stable the report has regions only. */
function hasBranchCoverage(context: RustContext): boolean {
  const result = execute(context, ['rustc', '--version']);
  return succeeded(result) && NIGHTLY.test(result.stdout);
}

function junitFile(context: RustContext): string {
  return path.join(context.targetDirectory, JUNIT_FILE);
}

/** A nextest profile of nitpicker's own: no fail-fast, and a JUnit report in the build folder. */
function toolConfig(context: RustContext): string {
  return [
    `[profile.${PROFILE}]`,
    'fail-fast = false',
    '',
    `[profile.${PROFILE}.junit]`,
    `path = ${JSON.stringify(junitFile(context))}`,
    '',
  ].join('\n');
}

function nextestArguments(context: RustContext): string[] {
  const config = path.join(context.targetDirectory, TOOL_CONFIG_FILE);
  writeFileSync(config, toolConfig(context));
  return ['--no-tests=pass', '--tool-config-file', `nitpicker:${config}`, '--profile', PROFILE];
}

function testCommand(
  context: RustContext,
  { workspace, nextest, branch }: { workspace: CargoWorkspace; nextest: boolean; branch: boolean },
): string[] {
  const wholeWorkspace =
    path.resolve(workspace.workspaceRoot) === path.resolve(context.projectRoot);
  return [
    'cargo',
    'llvm-cov',
    nextest ? 'nextest' : 'test',
    '--no-report',
    ...(wholeWorkspace ? ['--workspace'] : []),
    ...(branch ? ['--branch'] : []),
    '--no-fail-fast',
    ...(nextest ? nextestArguments(context) : []),
  ];
}

function testsOf(
  context: RustContext,
  result: ProcessResult,
  nextest: boolean,
): TestResult[] | undefined {
  if (!nextest) {
    return parseLibtestOutput(result.stdout);
  }
  const report = junitFile(context);
  return existsSync(report) ? parseNextestJunit(readFileSync(report, 'utf8')) : undefined;
}

function coverageReport(context: RustContext, branch: boolean): string {
  const file = path.join(context.targetDirectory, COVERAGE_FILE);
  rmSync(file, { force: true });
  const base = ['cargo', 'llvm-cov', 'report', '--json', '--output-path', file];
  const command = branch ? [...base, '--branch'] : base;
  const result = execute(context, command);
  if (!succeeded(result) || !existsSync(file)) {
    throw failure(context, { command, result, rule: TEST_RULE });
  }
  return readFileSync(file, 'utf8');
}

function unexplained(result: ProcessResult, tests: readonly TestResult[]): boolean {
  if (result.error !== undefined) {
    return true;
  }
  return result.status !== 0 && !tests.some(({ outcome }) => outcome === 'failed');
}

/**
 * Runs the tests once, under coverage: with cargo-nextest when it is installed (its JUnit report
 * gives each test's time), else with `cargo test`. A test build that does not compile is left to
 * the build check of the main Rust analyzer, which reports the compile error.
 */
export function runTests(context: RustContext, workspace: CargoWorkspace): TestRun {
  const nextest = hasNextest(context);
  const branch = hasBranchCoverage(context);
  rmSync(junitFile(context), { force: true });
  const command = testCommand(context, { workspace, nextest, branch });
  const result = execute(context, command);
  const tests = testsOf(context, result, nextest);
  const runner = nextest ? 'nextest' : 'cargo test';
  if (result.error === undefined && COMPILE_FAILED.test(result.stderr) && !tests?.length) {
    return { runner, tests: [], built: false, branchCoverage: branch };
  }
  if (tests === undefined || unexplained(result, tests)) {
    throw failure(context, { command, result, rule: TEST_RULE });
  }
  return {
    runner,
    tests,
    built: true,
    branchCoverage: branch,
    coverage: coverageReport(context, branch),
  };
}
