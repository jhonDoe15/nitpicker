import { describe, expect, it } from 'vitest';
import { clippy } from './clippy-run.mts';
import { compilerMessage } from '../test-support/cargo-messages.mts';
import type { ProcessResult, RustContext } from '../rust-types.mts';

function built(projectRoot: string, result: ProcessResult) {
  const calls: (readonly string[])[] = [];
  const context: RustContext = {
    projectRoot,
    environment: {},
    spawn: (_program, args) => {
      calls.push(args);
      return result;
    },
    timeoutMs: 1000,
    targetDirectory: '/cache/head',
  };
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
});
