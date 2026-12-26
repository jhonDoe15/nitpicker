import { describe, expect, it } from 'vitest';
import { temporaryRootMaker } from '../../../../core/test-support/temporary-roots.mts';
import { execute, failure, run } from './cargo-process.mts';
import type { ProcessResult, RustContext, Spawn } from '../rust-types.mts';

const temporaryRoot = temporaryRootMaker('cargo-process-');
const TWO_MINUTES_MS = 120_000;

function contextOf(spawn?: Spawn): RustContext {
  return {
    projectRoot: '/work',
    liveRoot: '/work',
    environment: {},
    spawn,
    timeoutMs: TWO_MINUTES_MS,
    targetDirectory: '/cache/head',
    snapshot: 'head',
  };
}

function replying(result: ProcessResult): RustContext {
  return contextOf(() => result);
}

function messageOf(command: readonly string[], result: ProcessResult): string {
  return failure(contextOf(), { command, result, rule: 'cargo-failed' }).message;
}

function exited(status: number | null, stdout = '', stderr = ''): ProcessResult {
  return { status, stdout, stderr };
}

function spawnError(error: { readonly code?: string; readonly message?: string }): ProcessResult {
  return { ...exited(null), error };
}

describe('execute', () => {
  it('runs the command with spawnSync in the project root when no spawn is given', () => {
    const root = temporaryRoot();
    const context = { ...contextOf(), projectRoot: root };

    const result = execute(context, [
      process.execPath,
      '-e',
      'process.stdout.write(process.cwd())',
    ]);

    expect([result.status, result.stdout]).toEqual([0, root]);
  });

  it('runs in the given folder and passes the input and the cargo settings', () => {
    const calls: unknown[] = [];
    const context = contextOf((program, args, options) => {
      calls.push([program, args, options.cwd, options.input, options.env]);
      return exited(0);
    });

    execute(context, ['rustfmt', '--emit', 'stdout'], { cwd: '/work/src', input: 'fn a() {}' });

    expect(calls).toEqual([
      [
        'rustfmt',
        ['--emit', 'stdout'],
        '/work/src',
        'fn a() {}',
        { CARGO_TARGET_DIR: '/cache/head', CARGO_TERM_COLOR: 'never', RUST_BACKTRACE: '0' },
      ],
    ]);
  });

  it('leaves the build folder to the tool when it makes its own copy of the project', () => {
    const calls: unknown[] = [];
    const context = {
      ...contextOf((_program, _args, options) => {
        calls.push(options.env);
        return exited(0);
      }),
      environment: { CARGO_TARGET_DIR: '/project/target', PATH: '/bin' },
    };

    execute(context, ['cargo', 'mutants'], { targetDirectory: 'own' });

    expect(calls).toEqual([{ PATH: '/bin', CARGO_TERM_COLOR: 'never', RUST_BACKTRACE: '0' }]);
  });
});

describe('missing tools', () => {
  it('names the install command of a cargo tool the preset does not bundle', () => {
    const missing = { status: 101, stdout: '', stderr: 'error: no such command: `deny`' };

    expect(() =>
      run(replying(missing), ['cargo', 'deny', 'check'], { rule: 'cargo-deny-failed' }),
    ).toThrow(
      'cargo deny is not installed: run `cargo install cargo-deny --locked` (nitpicker does not bundle it)',
    );
  });
});

describe('run', () => {
  it('returns the result of an accepted exit status', () => {
    const result = exited(1, 'listed');

    expect(run(replying(result), ['cargo', 'fmt'], { rule: 'fmt', accepted: [0, 1] })).toBe(result);
  });

  it('fails a command that ended without a status', () => {
    expect(() =>
      run(replying(exited(null)), ['cargo', 'build'], { rule: 'cargo-build-failed' }),
    ).toThrow(
      Object.assign(new Error('cargo build exited null:\nno diagnostic output'), {
        rule: 'cargo-build-failed',
      }),
    );
  });
});

describe('failure', () => {
  it('carries the rule of the failed step', () => {
    expect(failure(contextOf(), { command: ['cargo'], result: exited(1), rule: 'r' })).toEqual(
      Object.assign(new Error('cargo exited 1:\nno diagnostic output'), { rule: 'r' }),
    );
  });

  it('labels the command by its program and subcommand, and leaves options out of the label', () => {
    expect(
      [['cargo'], ['cargo', '--version'], ['cargo', 'test']].map((command) =>
        messageOf(command, exited(2, 'out', 'err')),
      ),
    ).toEqual([
      'cargo exited 2:\nout\nerr',
      'cargo exited 2:\nout\nerr',
      'cargo test exited 2:\nout\nerr',
    ]);
  });

  it('keeps only the tail of long output', () => {
    expect(messageOf(['cargo', 'build'], exited(101, 'x'.repeat(5000)))).toBe(
      `cargo build exited 101:\n...${'x'.repeat(3000)}`,
    );
  });

  it('names a missing program, cargo with the way to install it', () => {
    expect(messageOf(['cargo', 'metadata'], spawnError({ code: 'ENOENT' }))).toBe(
      'cargo was not found on the PATH: install the Rust toolchain the project pins (https://rustup.rs) or put its bin folder on the PATH',
    );
    expect(messageOf(['rustfmt', '--emit'], spawnError({ code: 'ENOENT' }))).toBe(
      'rustfmt was not found',
    );
  });

  it('says how long a command ran before it timed out', () => {
    expect(messageOf(['cargo', 'clippy'], spawnError({ code: 'ETIMEDOUT' }))).toBe(
      'cargo clippy timed out after 2 minutes',
    );
  });

  it('passes on any other spawn error', () => {
    expect(
      [spawnError({ code: 'EACCES', message: 'spawn cargo EACCES' }), spawnError({})].map(
        (result) => messageOf(['cargo', 'fmt'], result),
      ),
    ).toEqual(['cargo fmt could not run: spawn cargo EACCES', 'cargo fmt could not run: ']);
  });

  it('names the rustup component a missing clippy or rustfmt needs, and only for those', () => {
    const missing = exited(1, '', "error: 'cargo-fmt' is not installed for the toolchain");

    expect(
      [['cargo', 'fmt'], ['cargo', 'clippy'], ['cargo', 'doc'], ['cargo']].map((command) =>
        messageOf(command, missing),
      ),
    ).toEqual([
      'cargo fmt is not installed for this toolchain: run `rustup component add rustfmt`',
      'cargo clippy is not installed for this toolchain: run `rustup component add clippy`',
      "cargo doc exited 1:\nerror: 'cargo-fmt' is not installed for the toolchain",
      "cargo exited 1:\nerror: 'cargo-fmt' is not installed for the toolchain",
    ]);
  });
});

describe("the engine's log", () => {
  it('is not passed to cargo, which runs the code of the project', () => {
    const calls: unknown[] = [];
    const context = {
      ...contextOf((_program, _args, options) => {
        calls.push(options.env?.['NITPICKER_ENGINE_CRASHES']);
        return exited(0);
      }),
      environment: { NITPICKER_ENGINE_CRASHES: '/log' },
    };

    execute(context, ['cargo', 'test']);

    expect(calls).toEqual([undefined]);
  });
});
