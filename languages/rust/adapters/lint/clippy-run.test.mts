import { describe, expect, it } from 'vitest';
import { clippy } from './clippy-run.mts';
import { compilerMessage, replyingContext } from '../test-support/cargo-messages.mts';
import type { ProcessResult, Spawn } from '../rust-types.mts';

function built(projectRoot: string, result: ProcessResult) {
  const { context, calls } = replyingContext(projectRoot, result);
  const diagnostics = clippy(context, { workspaceRoot: '/work', packages: [] });
  return { diagnostics, command: calls.map((args) => args.slice(0, 4)) };
}

const COMPILE_ERROR = compilerMessage({
  level: 'error',
  code: 'E0425',
  text: 'cannot find value `x` in this scope',
  spans: [{ file: 'crates/app/src/lib.rs', line: 2 }],
});

describe('clippy', () => {
  it('builds only the member package when the project is one package of a larger workspace', () => {
    const { diagnostics, command } = built('/work/crates/app', {
      status: 101,
      stdout: COMPILE_ERROR,
      stderr: '',
    });

    expect(command).toEqual([['clippy', '--all-targets', '--keep-going', '--message-format=json']]);
    expect(diagnostics.map(({ file, line, error }) => [file, line, error])).toEqual([
      ['src/lib.rs', 2, true],
    ]);
  });

  it('names the checkout to cargo, so it does not replay the lints of another one', () => {
    const checkoutOf = (workspaceRoot: string) => {
      const { context, calls } = replyingContext(workspaceRoot, {
        status: 0,
        stdout: '',
        stderr: '',
      });
      clippy(context, { workspaceRoot, packages: [] });
      return calls.map((args) => args.at(-1));
    };

    expect(checkoutOf('/tmp/first')).toEqual([
      expect.stringMatching(/^nitpicker_checkout="[0-9a-f]{64}"$/u),
    ]);
    expect(checkoutOf('/tmp/second')).not.toEqual(checkoutOf('/tmp/first'));
    expect(checkoutOf('/tmp/first')).toEqual(checkoutOf('/tmp/first'));
  });

  it('leaves out a lint that is off but too new to name to every clippy', () => {
    const lint = (code: string) =>
      compilerMessage({
        level: 'warning',
        code,
        text: code,
        spans: [{ file: 'src/lib.rs', line: 1 }],
      });
    const { context, calls } = replyingContext('/work', {
      status: 0,
      stdout: [lint('clippy::assert_is_empty'), lint('clippy::todo')].join('\n'),
      stderr: '',
    });

    expect(
      clippy(context, { workspaceRoot: '/work', packages: [] }).map(({ rule }) => rule),
    ).toEqual(['todo']);
    expect(calls.flat()).not.toContain('clippy::assert_is_empty');
  });

  it('fails a build that cargo could not start', () => {
    expect(() =>
      built('/work', { status: null, stdout: '', stderr: '', error: { code: 'ENOENT' } }),
    ).toThrow(
      Object.assign(
        new Error(
          'cargo was not found on the PATH: install the Rust toolchain the project pins (https://rustup.rs) or put its bin folder on the PATH',
        ),
        {
          rule: 'cargo-clippy-failed',
        },
      ),
    );
  });

  it('lints again without failing when a denied lint stopped the build of another member', () => {
    const lint = (level: string, file: string, code: string) =>
      compilerMessage({ level, code, text: code, spans: [{ file, line: 1 }] });
    const replies: ProcessResult[] = [
      {
        status: 101,
        stdout: lint('error', 'crates/core/src/lib.rs', 'clippy::unwrap_used'),
        stderr: '',
      },
      {
        status: 0,
        stdout: [
          lint('warning', 'crates/core/src/lib.rs', 'clippy::unwrap_used'),
          lint('warning', 'crates/app/src/lib.rs', 'clippy::todo'),
        ].join('\n'),
        stderr: '',
      },
    ];
    const { context } = replyingContext('/work/crates/app', { status: 0, stdout: '', stderr: '' });
    const flags: (readonly string[])[] = [];
    const spawn: Spawn = (_program, args) => {
      flags.push(args.slice(-2));
      return replies[flags.length - 1] ?? { status: 1, stdout: '', stderr: '' };
    };

    const diagnostics = clippy({ ...context, spawn }, { workspaceRoot: '/work', packages: [] });

    expect(diagnostics.map(({ rule, file }) => [rule, file])).toEqual([['todo', 'src/lib.rs']]);
    expect(flags).toHaveLength(2);
    expect(flags[1]).toEqual(['--cap-lints', 'warn']);
  });

  it('says which file of another package does not compile, on the manifest', () => {
    const stdout = COMPILE_ERROR.replace('crates/app', 'crates/core');

    const { diagnostics } = built('/work/crates/app', { status: 101, stdout, stderr: 'broken' });

    expect(diagnostics).toEqual([
      {
        tool: 'build',
        rule: 'compile-error',
        file: 'Cargo.toml',
        line: 1,
        message:
          'A package this one builds on does not compile, so clippy could not check this one in full: ' +
          'crates/core/src/lib.rs:2: cannot find value `x` in this scope. ' +
          'The code does not compile; fix it before anything else is checked.',
        error: true,
      },
    ]);
  });

  it('fails when the build stops without an error that names a line', () => {
    expect(() => built('/work', { status: 101, stdout: '', stderr: 'broken' })).toThrow(
      'cargo clippy exited 101',
    );
  });
});
