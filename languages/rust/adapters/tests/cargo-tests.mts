import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { execute, failure, run } from '../execution/cargo-process.mts';
import { workspaceArguments } from '../execution/cargo-scope.mts';
import { forgetLastBuild } from '../execution/build-folders/last-build.mts';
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

const CARGO = 'cargo';
const NEXTEST = 'nextest';
const BUILD_FOLDER = 'llvm-cov-target';
const TEST_RULE = 'cargo-llvm-cov-failed';
const LLVM_COV = 'llvm-cov';
const CLEAN_COMMAND = [CARGO, LLVM_COV, 'clean', '--workspace'];
const PROFILE = 'default-nitpicker';
const JUNIT_FILE = 'nextest-junit.xml';
const TOOL_CONFIG_FILE = 'nitpicker-nextest.toml';
const COVERAGE_FILE = 'coverage.json';
const COMPILE_FAILED = /error: could not compile/u;
const NO_FUNCTIONS = /failed to load coverage: .*: no coverage data found/u;
const NOT_INCREMENTAL = { CARGO_INCREMENTAL: '0' };
const NIGHTLY = /-nightly\b|\bnightly\b/u;

function succeeded(result: ProcessResult): boolean {
  return result.error === undefined && result.status === 0;
}

function hasNextest(context: RustContext): boolean {
  return succeeded(execute(context, [CARGO, NEXTEST, '--version']));
}

function hasBranchCoverage(context: RustContext): boolean {
  const result = execute(context, ['rustc', '--version']);
  return succeeded(result) && NIGHTLY.test(result.stdout);
}

function junitFile(context: RustContext): string {
  return path.join(context.targetDirectory, JUNIT_FILE);
}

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
  return [
    CARGO,
    LLVM_COV,
    nextest ? NEXTEST : 'test',
    '--no-report',
    ...workspaceArguments(context, workspace),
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

function coverageReport(context: RustContext, branch: boolean): string | undefined {
  const file = path.join(context.targetDirectory, COVERAGE_FILE);
  rmSync(file, { force: true });
  const base = [CARGO, LLVM_COV, 'report', '--json', '--output-path', file];
  const command = branch ? [...base, '--branch'] : base;
  const result = execute(context, command);
  if (!succeeded(result) && NO_FUNCTIONS.test(result.stderr)) {
    return undefined;
  }
  if (!(succeeded(result) && existsSync(file))) {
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
 * the build check of the main Rust analyzer, which reports the compile error. The build folder is
 * reused, so what an earlier run left of the workspace members and its coverage counts goes first;
 * the built dependencies stay.
 */
export function runTests(given: RustContext, workspace: CargoWorkspace): TestRun {
  const context = { ...given, environment: { ...given.environment, ...NOT_INCREMENTAL } };
  const nextest = hasNextest(context);
  const branch = hasBranchCoverage(context);
  rmSync(junitFile(context), { force: true });
  forgetLastBuild(path.join(context.targetDirectory, BUILD_FOLDER), workspace);
  run(context, CLEAN_COMMAND, { rule: TEST_RULE });
  const command = testCommand(context, { workspace, nextest, branch });
  const result = execute(context, command);
  const tests = testsOf(context, result, nextest);
  const runner = nextest ? NEXTEST : 'cargo test';
  if (
    result.error === undefined &&
    COMPILE_FAILED.test(result.stderr) &&
    (tests === undefined || tests.length === 0)
  ) {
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
