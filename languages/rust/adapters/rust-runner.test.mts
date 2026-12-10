import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { temporaryRootMaker, writeFiles } from '../../java/__tests__/temporary-roots.mts';
import { analyzeRustSnapshot, runRustCli } from './rust-runner.mts';
import { compilerMessage, metadataJson } from './test-support/cargo-messages.mts';
import { fieldOf } from '../../../shared/values/readers.mts';
import type { ProcessResult, Spawn } from './rust-types.mts';

const temporaryRoot = temporaryRootMaker('rust-runner-');

afterEach(() => {
  vi.unstubAllEnvs();
});

function project(): string {
  const root = temporaryRoot();
  writeFiles(root, { 'src/lib.rs': 'pub fn a() -> i32 {\n    b().unwrap()\n}\n' });
  return root;
}

function result(stdout: string, status = 0, stderr = ''): ProcessResult {
  return { stdout, stderr, status };
}

function fakeCargo(root: string, outputs: Readonly<Record<string, ProcessResult>>) {
  const calls: { args: readonly string[]; env: unknown }[] = [];
  const spawn: Spawn = (_program, args, options) => {
    calls.push({ args, env: options.env });
    return outputs[args[0] ?? ''] ?? result('');
  };
  return { spawn, calls, environment: { XDG_CACHE_HOME: path.join(root, '.cache') } };
}

describe('analyzeRustSnapshot', () => {
  it('turns the format check and the clippy build into findings', () => {
    const root = project();
    const cargo = fakeCargo(root, {
      metadata: result(metadataJson(root)),
      fmt: result(`${root}/src/lib.rs\n`, 1),
      clippy: result(
        compilerMessage({
          level: 'warning',
          code: 'clippy::unwrap_used',
          text: 'used `unwrap()` on a `Result` value',
          spans: [{ file: 'src/lib.rs', line: 2 }],
        }),
      ),
    });

    const { findings } = analyzeRustSnapshot({ projectRoot: root, ...cargo });

    expect(findings.map(({ tool, rule, path: file }) => `${tool}/${rule} ${file}`)).toEqual([
      'rustfmt/format src/lib.rs',
      'clippy/unwrap_used src/lib.rs',
    ]);
    expect(cargo.calls.map(({ args }) => args.slice(0, 3).join(' '))).toEqual([
      'metadata --no-deps --format-version',
      'fmt --all --check',
      'clippy --workspace --all-targets',
    ]);
    expect(JSON.stringify(cargo.calls[2]?.env)).toContain(path.join(root, '.cache', 'nitpicker'));
  });

  it('builds where the project points CARGO_TARGET_DIR', () => {
    const root = project();
    const cargo = fakeCargo(root, { metadata: result(metadataJson(root)) });

    analyzeRustSnapshot({
      projectRoot: root,
      spawn: cargo.spawn,
      environment: { CARGO_TARGET_DIR: 'build/cargo' },
    });

    expect(JSON.stringify(cargo.calls[0]?.env)).toContain(
      path.join(root, 'build/cargo/nitpicker/head'),
    );
  });

  it('applies the exceptions of the config to the lint findings', () => {
    const root = project();
    const cargo = fakeCargo(root, {
      metadata: result(metadataJson(root)),
      clippy: result(
        compilerMessage({
          level: 'warning',
          code: 'clippy::unwrap_used',
          text: 'used `unwrap()`',
          spans: [{ file: 'src/lib.rs', line: 2 }],
        }),
      ),
    });

    const { findings } = analyzeRustSnapshot({
      projectRoot: root,
      ...cargo,
      policy: {
        exceptions: [{ rule: 'clippy/unwrap_used', paths: ['src/lib.rs'] }],
      },
    });

    expect(findings).toEqual([]);
  });

  it('reports a failed step as a tool error with the command to fix it', () => {
    const root = project();
    const cargo = fakeCargo(root, {
      metadata: result(metadataJson(root)),
      clippy: result('', 1, 'error: no such command: `clippy`\n'),
    });

    const { findings } = analyzeRustSnapshot({ projectRoot: root, ...cargo });

    expect(findings.map(({ tool, rule, classification }) => [tool, rule, classification])).toEqual([
      ['rust', 'cargo-clippy-failed', 'tool-error'],
    ]);
    expect(findings[0]?.message).toMatch(
      /^cargo clippy is not installed .*`rustup component add clippy`$/u,
    );
  });

  it('fails a format check that rustup refused and a build that failed outside the project', () => {
    const root = project();
    const warning = compilerMessage({
      level: 'warning',
      code: 'clippy::unwrap_used',
      text: 'used `unwrap()`',
      spans: [{ file: 'src/lib.rs', line: 2 }],
    });
    const cargo = fakeCargo(root, {
      metadata: result(metadataJson(root)),
      fmt: result('', 1, "error: 'cargo-fmt' is not installed for the toolchain 'stable'\n"),
      clippy: result(warning, 101),
    });

    const { findings } = analyzeRustSnapshot({ projectRoot: root, ...cargo });

    expect(findings.map(({ rule }) => rule).toSorted()).toEqual([
      'cargo-clippy-failed',
      'cargo-fmt-failed',
    ]);
  });

  it('names a missing cargo', () => {
    const root = project();
    const missing: Spawn = () => ({
      stdout: '',
      stderr: '',
      status: null,
      error: Object.assign(new Error('spawn cargo ENOENT'), { code: 'ENOENT' }),
    });

    const { findings } = analyzeRustSnapshot({
      projectRoot: root,
      spawn: missing,
      environment: { XDG_CACHE_HOME: path.join(root, '.cache') },
    });

    expect(findings.map(({ rule, message }) => `${rule}: ${message.slice(0, 31)}`)).toEqual([
      'cargo-metadata-failed: cargo was not found on the PATH',
    ]);
  });
});

describe('the Rust steps', () => {
  it('reports a step that threw something other than an Error as a rust-failed tool error', () => {
    const root = project();
    const throwing: Spawn = () => {
      const value: unknown = 'cargo vanished';
      throw value;
    };

    const { findings } = analyzeRustSnapshot({
      projectRoot: root,
      spawn: throwing,
      environment: { XDG_CACHE_HOME: path.join(root, '.cache') },
    });

    expect(findings.map(({ rule, message }) => [rule, message])).toEqual([
      ['rust-failed', 'cargo vanished'],
    ]);
  });

  it('builds in the cache folder of the home directory when the project sets no cache folder', () => {
    const root = project();
    vi.stubEnv('HOME', root);
    const cargo = fakeCargo(root, { metadata: result(metadataJson(root)) });

    analyzeRustSnapshot({ projectRoot: root, spawn: cargo.spawn, environment: {} });

    expect(fieldOf(cargo.calls[0]?.env, 'CARGO_TARGET_DIR')).toMatch(
      new RegExp(`^${root}/\\.cache/nitpicker/cargo-target/[0-9a-f]{16}/head$`, 'u'),
    );
  });

  it('refuses a snapshot name that is not lower-case letters', () => {
    const root = project();

    expect(() => analyzeRustSnapshot({ projectRoot: root, policy: { snapshot: '../x' } })).toThrow(
      new Error('snapshot name ../x is not lower-case letters'),
    );
  });

  it('reads the legacy inventory and the baseline root of the policy', () => {
    const root = project();
    const cargo = fakeCargo(root, { metadata: result(metadataJson(root)) });

    const { findings } = analyzeRustSnapshot({
      projectRoot: root,
      ...cargo,
      policy: {
        legacyInventory: path.join(root, 'missing-inventory.json'),
        baselineRoot: root,
        snapshot: 'base',
      },
    });

    expect(findings).toEqual([]);
    expect(JSON.stringify(cargo.calls[0]?.env)).toContain(path.join('nitpicker', 'cargo-target'));
  });
});

describe('analyzeRustSnapshot parts', () => {
  it('names the part in its tool errors, so a missing tool fails only that part', () => {
    const root = project();
    const cargo = fakeCargo(root, {
      metadata: result(metadataJson(root)),
      deny: result('', 101, 'error: no such command: `deny`\n'),
    });

    const { findings } = analyzeRustSnapshot({
      projectRoot: root,
      ...cargo,
      part: 'rust-dependencies',
    });

    expect(findings.map(({ tool, rule }) => `${tool}/${rule}`)).toEqual([
      'rust-dependencies/cargo-deny-failed',
    ]);
  });

  it('mutates nothing in the base snapshot', () => {
    const root = project();
    const cargo = fakeCargo(root, { metadata: result(metadataJson(root)) });

    const { findings } = analyzeRustSnapshot({
      projectRoot: root,
      ...cargo,
      part: 'mutation',
      policy: { snapshot: 'base' },
    });

    expect(findings).toEqual([]);
    expect(cargo.calls.map(({ args }) => args[0])).toEqual(['metadata']);
  });
});

describe('runRustCli', () => {
  it('refuses a part it does not know', () => {
    const errors: string[] = [];
    const code = runRustCli({
      commandArguments: ['--project-root', project(), '--part', 'lint'],
      stdout: { write: () => true },
      stderr: { write: (text) => errors.push(text) },
      environment: {},
    });

    expect(code).toBe(2);
    expect(errors.join('')).toBe(
      'Rust analyzer failed: --part must be one of: rust, rust-tests, mutation, rust-dependencies\n',
    );
  });

  it('needs a project root', () => {
    const errors: string[] = [];
    const code = runRustCli({
      commandArguments: [],
      stdout: { write: () => true },
      stderr: { write: (text) => errors.push(text) },
      environment: {},
    });

    expect(code).toBe(2);
    const usage =
      'Rust analyzer failed: Usage: nitpicker rust-analysis --project-root <directory> ';
    expect(errors.join('').startsWith(usage)).toBe(true);
  });
});
