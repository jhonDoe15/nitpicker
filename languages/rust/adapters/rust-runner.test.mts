import { chmodSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { temporaryRootMaker, writeFiles } from '../../../core/test-support/temporary-roots.mts';
import { analyzeRustSnapshot } from './rust-runner.mts';
import { createRustContext } from './rust-steps.mts';
import { compilerMessage, metadataJson } from './test-support/cargo-messages.mts';
import { fieldOf } from '../../../shared/values/readers.mts';
import type { FindingRow, ProcessResult, Spawn } from './rust-types.mts';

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

    expect(fieldOf(cargo.calls[0]?.env, 'CARGO_TARGET_DIR')).toMatch(
      new RegExp(`^${root}/build/cargo/nitpicker/[0-9a-f]{16}/head$`, 'u'),
    );
  });

  it.each([
    ['one folder', 'registry+https://github.com/rust-lang/crates.io-index', 1],
    ['a folder each, when a package is built by path,', null, 2],
  ])('builds the checkouts of a project in %s', (_name, source, folders) => {
    const [liveRoot, checkouts] = [temporaryRoot(), [project(), project()]];
    const packages = [{ id: 'helper', source }];
    const metadata = result(JSON.stringify({ workspace_members: [], packages }));

    const built = checkouts.map((projectRoot) => {
      const cargo = fakeCargo(liveRoot, { metadata });
      analyzeRustSnapshot({ projectRoot, ...cargo, policy: { liveRoot } });
      return fieldOf(cargo.calls.at(-1)?.env, 'CARGO_TARGET_DIR');
    });

    expect(new Set(built).size).toBe(folders);
  });

  it('runs no cargo check when every package is a project of its own', () => {
    const root = project();
    const cargo = fakeCargo(root, { metadata: result(metadataJson(root, '2021', 'crates/a')) });

    analyzeRustSnapshot({ projectRoot: root, ...cargo, policy: { nestedProjects: ['crates/a'] } });

    expect(cargo.calls.map(({ args }) => args[0])).toEqual(['metadata']);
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
      part: MUTATION_PART,
      policy: { snapshot: 'base' },
    });

    expect(findings).toEqual([]);
    expect(cargo.calls.map(({ args }) => args[0])).toEqual(['metadata']);
  });
});

const TESTS_PART = 'rust-tests';
const MUTATION_PART = 'mutation';
const LIBTEST = 'test tests::picks ... ok\n';
const PARTS_SOURCE = [
  'pub fn pick(a: bool) -> u8 {',
  '    if a { 1 } else { 2 }',
  '}',
  '#[cfg(test)]',
  'mod tests {',
  '    fn helper() {}',
  '}',
  '',
].join('\n');

function partsProject(): string {
  const root = temporaryRoot();
  writeFiles(root, { 'src/lib.rs': PARTS_SOURCE, 'tests/it.rs': 'fn setup() {}\n' });
  return root;
}

function reportOf(root: string): string {
  const withFile = (file: string, regions: number[][], branches: number[][]) => ({
    name: '_f',
    count: 1,
    filenames: [path.join(root, file)],
    regions,
    branches,
  });
  return JSON.stringify({
    data: [
      {
        functions: [
          withFile(
            'src/lib.rs',
            [
              [1, 1, 9, 2, 1, 0, 0, 0],
              [2, 12, 2, 13, 0, 0, 0, 0],
            ],
            [[2, 8, 2, 9, 1, 0, 0, 4, 0]],
          ),
          withFile('src/lib.rs', [[6, 5, 6, 19, 1, 0, 0, 0]], []),
          withFile('tests/it.rs', [[1, 1, 1, 14, 1, 0, 0, 0]], []),
        ],
      },
    ],
  });
}

function testsSpawn(root: string, { toolchain, test }: { toolchain: string; test: ProcessResult }) {
  const calls: string[] = [];
  const spawn: Spawn = (program, args) => {
    calls.push([program, ...args].join(' '));
    if (program === 'rustc') {
      return result(toolchain);
    }
    if (args[0] === 'metadata') {
      return result(metadataJson(root));
    }
    if (args[0] === 'nextest') {
      return result('', 101, 'error: no such command: `nextest`');
    }
    if (args[1] === 'test') {
      return test;
    }
    const at = args.indexOf('--output-path');
    if (at !== -1) {
      writeFileSync(args[at + 1] ?? '', reportOf(root));
    }
    return result('');
  };
  return { spawn, calls, environment: { XDG_CACHE_HOME: path.join(root, '.cache') } };
}

function summary(findings: readonly FindingRow[]): string[][] {
  return findings.map(({ tool, rule, message }) => [tool, rule, message.split('. ')[1] ?? '']);
}

describe('the rust-tests part', () => {
  it('reports the branches and CRAP score of production code, leaving test code out', () => {
    const root = partsProject();
    const cargo = testsSpawn(root, { toolchain: 'rustc 1.97.0-nightly', test: result(LIBTEST) });

    const { findings } = analyzeRustSnapshot({
      projectRoot: root,
      ...cargo,
      part: TESTS_PART,
      policy: { crapLimit: 1.5 },
    });

    expect(summary(findings)).toEqual([
      ['coverage', 'changed-branch-coverage', 'Not taken: `a` is false (line 2)'],
      [
        'crap',
        'crap-score-limit',
        'Test its uncovered branches, or split a branchy part into its own function',
      ],
    ]);
  });

  it('reports the lines no test reaches when the toolchain measures no branches', () => {
    const root = partsProject();
    const cargo = testsSpawn(root, { toolchain: 'rustc 1.97.0', test: result(LIBTEST) });

    const { findings } = analyzeRustSnapshot({ projectRoot: root, ...cargo, part: TESTS_PART });

    expect(summary(findings)).toEqual([
      ['coverage', 'changed-branch-coverage', 'Not taken: `1` (line 2)'],
    ]);
  });

  it('reports nothing about coverage when the tests do not compile', () => {
    const root = partsProject();
    const cargo = testsSpawn(root, {
      toolchain: 'rustc 1.97.0',
      test: result('', 101, 'error: could not compile `demo`'),
    });

    const { findings } = analyzeRustSnapshot({ projectRoot: root, ...cargo, part: TESTS_PART });

    expect(summary(findings)).toEqual([]);
  });
});

describe('the mutation part', () => {
  it('mutates the head snapshot with cargo-mutants', () => {
    const root = project();
    const cargo = fakeCargo(root, { metadata: result(metadataJson(root)) });

    const { findings } = analyzeRustSnapshot({ projectRoot: root, ...cargo, part: MUTATION_PART });

    expect(findings).toEqual([]);
    expect(cargo.calls.map(({ args }) => args[0])).toEqual(['metadata', 'mutants']);
  });

  it('mutates nothing when the policy turns mutation off', () => {
    const root = project();
    const cargo = fakeCargo(root, { metadata: result(metadataJson(root)) });

    const { findings } = analyzeRustSnapshot({
      projectRoot: root,
      ...cargo,
      part: MUTATION_PART,
      policy: { mutationOff: true },
    });

    expect(findings).toEqual([]);
    expect(cargo.calls.map(({ args }) => args[0])).toEqual(['metadata']);
  });
});

describe('the Rust rules and parts', () => {
  it('reports an engine that fails as a rust-rules-failed tool error', () => {
    const root = project();
    const engine = path.join(root, 'engine');
    writeFileSync(
      engine,
      `#!${process.execPath}\nprocess.stderr.write('broken\\n');\nprocess.exit(2);\n`,
    );
    chmodSync(engine, 0o755);
    const cargo = fakeCargo(root, { metadata: result(metadataJson(root)) });

    const { findings } = analyzeRustSnapshot({
      projectRoot: root,
      spawn: cargo.spawn,
      environment: { ...cargo.environment, NITPICKER_ENGINE: engine },
    });

    expect(findings.map(({ tool, rule, message }) => [tool, rule, message])).toEqual([
      ['rust', 'rust-rules-failed', 'the Rust rules did not run: broken'],
    ]);
  });

  it('reports a structure answer it cannot read as a tool error and keeps the other findings', () => {
    const root = project();
    const engine = path.join(root, 'engine');
    writeFileSync(
      engine,
      [
        `#!${process.execPath}`,
        "const { writeFileSync } = require('node:fs');",
        "const out = process.argv[process.argv.indexOf('--out') + 1];",
        "writeFileSync(out, process.argv[2] === 'rust-structure' ? '{\"functions\":[{}]}' : '{}');",
        '',
      ].join('\n'),
    );
    chmodSync(engine, 0o755);
    const cargo = fakeCargo(root, { metadata: result(metadataJson(root)) });

    const { findings } = analyzeRustSnapshot({
      projectRoot: root,
      spawn: cargo.spawn,
      environment: { ...cargo.environment, NITPICKER_ENGINE: engine },
    });

    expect(findings.map(({ rule }) => rule)).toEqual(['rust-failed', 'rust-rules-failed']);
  });

  it('refuses a part that has no analysis', () => {
    const root = project();
    const cargo = fakeCargo(root, { metadata: result(metadataJson(root)) });

    expect(() => analyzeRustSnapshot({ projectRoot: root, ...cargo, part: 'lint' })).toThrow(
      new Error('No Rust analyzer part is named lint'),
    );
  });
});

describe('createRustContext', () => {
  it('fails on the configured cache when neither it nor the temporary folder can hold files', () => {
    const root = project();
    const blocked = path.join(root, 'blocked');
    writeFileSync(blocked, '');
    vi.stubEnv('TMPDIR', blocked);

    expect(() =>
      createRustContext({ projectRoot: root, environment: { XDG_CACHE_HOME: blocked } }),
    ).toThrow(path.join(blocked, 'nitpicker'));
  });
});
