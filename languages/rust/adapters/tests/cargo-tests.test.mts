import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryRootMaker } from '../../../../core/test-support/temporary-roots.mts';
import { runTests } from './cargo-tests.mts';
import type { ProcessResult, RustContext, Spawn } from '../rust-types.mts';

const temporaryRoot = temporaryRootMaker('rust-tests-');

type Replies = (args: readonly string[]) => ProcessResult;

function contextOf(reply: Replies): {
  context: RustContext;
  calls: string[];
  incremental: ReadonlySet<string | undefined>;
} {
  const root = temporaryRoot();
  const calls: string[] = [];
  const incremental = new Set<string | undefined>();
  const spawn: Spawn = (program, args, { env }) => {
    calls.push([program, ...args].join(' '));
    incremental.add(env?.['CARGO_INCREMENTAL']);
    return reply(args);
  };
  return {
    context: {
      projectRoot: root,
      liveRoot: root,
      environment: { CARGO_INCREMENTAL: '1' },
      spawn,
      timeoutMs: 1000,
      targetDirectory: root,
      snapshot: 'head',
    },
    calls,
    incremental,
  };
}

const OK: ProcessResult = { status: 0, stdout: '', stderr: '' };
const MISSING: ProcessResult = {
  status: 101,
  stdout: '',
  stderr: 'error: no such command: `nextest`',
};
const LIBTEST = 'running 1 test\ntest tests::adds ... ok\n\ntest result: ok. 1 passed\n';

function workspaceOf(context: RustContext) {
  return { workspaceRoot: context.projectRoot, packages: [] };
}

function reportWriter(args: readonly string[]): ProcessResult {
  const at = args.indexOf('--output-path');
  if (at !== -1) {
    writeFileSync(args[at + 1] ?? '', '{"data":[{"functions":[]}]}');
  }
  return OK;
}

describe('runTests', () => {
  it('builds without incremental data, whatever the project asks for', () => {
    const { context, incremental } = contextOf((args) => {
      writeFileSync(path.join(context.targetDirectory, 'nextest-junit.xml'), '<testsuites/>');
      return reportWriter(args);
    });

    runTests(context, workspaceOf(context));

    expect([...incremental]).toEqual(['0']);
  });

  it('runs cargo test under coverage when nextest is missing, then writes the JSON report', () => {
    const { context, calls } = contextOf((args) => {
      if (args[0] === 'nextest') {
        return MISSING;
      }
      if (args[1] === 'test') {
        return { status: 0, stdout: LIBTEST, stderr: '' };
      }
      return args[1] === 'report' ? reportWriter(args) : { ...OK, stdout: 'rustc 1.97.0' };
    });

    const run = runTests(context, workspaceOf(context));

    expect(run).toEqual({
      runner: 'cargo test',
      tests: [{ name: 'tests::adds', outcome: 'passed' }],
      built: true,
      branchCoverage: false,
      coverage: '{"data":[{"functions":[]}]}',
    });
    expect(calls.slice(2)).toEqual([
      'cargo llvm-cov clean --workspace',
      'cargo llvm-cov test --no-report --workspace --no-fail-fast',
      `cargo llvm-cov report --json --output-path ${path.join(context.targetDirectory, 'coverage.json')}`,
    ]);
  });

  it('runs nextest with its own profile and branch coverage on a nightly toolchain', () => {
    const { context, calls } = contextOf((args) => {
      if (args[0] === '--version') {
        return { ...OK, stdout: 'rustc 1.99.0-nightly (abc 2026-12-01)' };
      }
      if (args[1] === 'nextest') {
        writeFileSync(path.join(context.targetDirectory, 'nextest-junit.xml'), '<testsuites/>');
      }
      return reportWriter(args);
    });

    const run = runTests(context, workspaceOf(context));

    expect(run).toEqual({
      runner: 'nextest',
      tests: [],
      built: true,
      branchCoverage: true,
      coverage: '{"data":[{"functions":[]}]}',
    });
    expect(calls[3]).toBe(
      [
        'cargo llvm-cov nextest --no-report --workspace --branch --no-fail-fast --no-tests=pass',
        `--tool-config-file nitpicker:${path.join(context.targetDirectory, 'nitpicker-nextest.toml')}`,
        '--profile default-nitpicker',
      ].join(' '),
    );
  });

  it('leaves a test build that does not compile to the build check', () => {
    const { context } = contextOf((args) =>
      args[1] === 'test'
        ? { status: 101, stdout: '', stderr: 'error: could not compile `shop`' }
        : args[0] === 'nextest'
          ? MISSING
          : OK,
    );

    expect(runTests(context, workspaceOf(context))).toEqual({
      runner: 'cargo test',
      tests: [],
      built: false,
      branchCoverage: false,
    });
  });

  it('names the install command when cargo-llvm-cov is missing', () => {
    const { context } = contextOf((args) =>
      args[0] === 'llvm-cov'
        ? { status: 101, stdout: '', stderr: 'error: no such command: `llvm-cov`' }
        : MISSING,
    );

    expect(() => runTests(context, workspaceOf(context))).toThrow(
      'cargo install cargo-llvm-cov --locked',
    );
  });

  it('fails when the test run exits non-zero with no failing test to show for it', () => {
    const { context } = contextOf((args) => {
      if (args[0] === 'nextest') {
        return MISSING;
      }
      return args[1] === 'test' ? { status: 101, stdout: LIBTEST, stderr: 'stack overflow' } : OK;
    });

    expect(() => runTests(context, workspaceOf(context))).toThrow('stack overflow');
  });

  it('has no coverage for a crate without a single function', () => {
    const { context } = contextOf((args) => {
      if (args[0] === 'nextest') {
        return MISSING;
      }
      return args[1] === 'report'
        ? {
            status: 1,
            stdout: '',
            stderr: "error: failed to load coverage: 'deps/top-06': no coverage data found",
          }
        : OK;
    });

    const run = runTests(context, workspaceOf(context));

    expect(run.built).toBe(true);
    expect(run.coverage).toBeUndefined();
  });

  it('fails when the coverage report cannot be written', () => {
    const { context } = contextOf((args) => {
      if (args[0] === 'nextest') {
        return MISSING;
      }
      if (args[1] === 'report') {
        return { status: 1, stdout: '', stderr: 'llvm-tools-preview is missing' };
      }
      return args[1] === 'test' ? { ...OK, stdout: LIBTEST } : OK;
    });

    expect(() => runTests(context, workspaceOf(context))).toThrow('llvm-tools-preview is missing');
  });

  it('fails when the test command cannot be started', () => {
    const { context } = contextOf((args) => {
      if (args[0] === 'nextest') {
        return MISSING;
      }
      return args[1] === 'test'
        ? { status: null, stdout: '', stderr: '', error: { message: 'spawn failed' } }
        : OK;
    });

    expect(() => runTests(context, workspaceOf(context))).toThrow('spawn failed');
  });

  it('fails when nextest leaves no JUnit report', () => {
    const { context } = contextOf(() => ({ ...OK, stderr: 'nextest crashed' }));

    expect(() => runTests(context, workspaceOf(context))).toThrow('nextest crashed');
  });

  it('tests only the package of a workspace that is not the whole project', () => {
    const { context, calls } = contextOf((args) => {
      if (args[0] === 'nextest') {
        return MISSING;
      }
      if (args[1] === 'test') {
        return { ...OK, stdout: LIBTEST };
      }
      return args[1] === 'report' ? reportWriter(args) : OK;
    });

    runTests(context, { workspaceRoot: path.join(context.projectRoot, 'crate'), packages: [] });

    expect(calls[3]).toBe('cargo llvm-cov test --no-report --no-fail-fast');
  });
});
