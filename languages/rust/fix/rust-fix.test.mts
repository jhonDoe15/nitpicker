import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { editionOf } from './rust-fix.mts';
import { fixWorkingTree } from '../../../core/fix/run-fix.mts';
import { loadLanguages } from '../../../core/languages/language-table.mts';
import { fieldOf } from '../../../shared/values/readers.mts';
import { metadataJson } from '../adapters/test-support/cargo-messages.mts';
import { fixtureGit, useGitFixtures } from '../../../core/diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../../core/diff/git/test-support/fixture-files.mts';
import type { GitRepository } from '../../../core/diff/git/test-support/git-repository.mts';

await loadLanguages(['rust']);

const { createGitRepository, temporaryRoot } = useGitFixtures();
const CARGO_TOML = '[package]\nname = "demo"\nversion = "0.1.0"\nedition = "2021"\n';
const SYNTAX_ERROR = 'error: expected item, found `}`\n --> <stdin>:1:1\n';

type Invocation = {
  readonly command: string;
  readonly args: readonly string[];
  readonly input: string | undefined;
  readonly cwd: string | undefined;
};

const workspace = {
  workspaceRoot: '/work',
  packages: [
    { name: 'app', manifestPath: '/work/Cargo.toml', edition: '2021', targets: [] },
    { name: 'core', manifestPath: '/work/crates/core/Cargo.toml', edition: '2024', targets: [] },
  ],
};

function fakeRustfmt(root: string, reported: readonly string[] = ['src/lib.rs']) {
  const calls: Invocation[] = [];
  function execute(invocation: Invocation) {
    if (invocation.command === 'cargo' && invocation.args[0] === 'fmt') {
      if (reported.length === 0) {
        return { status: 1, stdout: '', stderr: 'error: expected item\n --> src/bad.rs:1:1\n' };
      }
      const listed = reported.map((name) => `${path.join(root, name)}\n`).join('');
      return { status: 1, stdout: listed, stderr: '' };
    }
    if (invocation.command === 'cargo') {
      return { status: 0, stdout: metadataJson(root), stderr: '' };
    }
    calls.push(invocation);
    const input = invocation.input ?? '';
    if (input.includes('BROKEN')) {
      return { status: 1, stdout: '', stderr: SYNTAX_ERROR };
    }
    return input.includes('CRASH')
      ? { status: 1, stdout: '', stderr: 'error: rustfmt.toml is invalid\n' }
      : { status: 0, stdout: input.replaceAll(/ {2,}/gu, ' '), stderr: '' };
  }
  return { executeFixCommand: execute, calls };
}

function topic(
  changes: Readonly<Record<string, string>>,
  base: Readonly<Record<string, string>> = {},
): GitRepository {
  const repository = createGitRepository(
    { 'Cargo.toml': CARGO_TOML, 'src/lib.rs': 'pub fn a() {}\n', ...base },
    { baseRef: 'base' },
  );
  fixtureGit(repository.root, ['checkout', '-q', '-b', 'topic']);
  writeFiles(repository.root, changes);
  return repository;
}

async function fix(
  repository: GitRepository,
  headPolicy: object = { exclude: [], conventions: {} },
  options: {
    dryRun?: boolean;
    allFiles?: boolean;
    selectedRules?: readonly string[];
    reported?: readonly string[];
  } = {},
) {
  const { reported, ...rest } = options;
  const tools = fakeRustfmt(repository.root, reported);
  const result = await fixWorkingTree({
    repositoryRoot: repository.root,
    projectRoot: repository.root,
    baseRef: 'base',
    executeFixCommand: tools.executeFixCommand,
    spawnEnvironment: { XDG_CACHE_HOME: temporaryRoot('nitpicker-rust-fix-cache-') },
    headPolicy,
    config: { preset: 'rust' },
    scope: undefined,
    environment: {},
    dryRun: false,
    selectedRules: undefined,
    allFiles: false,
    recipes: undefined,
    analyzeFixes: undefined,
    verifyMode: 'narrow',
    ...rest,
  });
  return { result, calls: tools.calls };
}

function read(repository: GitRepository, name: string): string {
  return readFileSync(path.join(repository.root, name), 'utf8');
}

describe('editionOf', () => {
  it('takes the edition of the package whose folder holds the file most closely', () => {
    expect(editionOf(workspace, '/work/crates/core/src/lib.rs')).toBe('2024');
    expect(editionOf(workspace, '/work/src/main.rs')).toBe('2021');
  });

  it('falls back to the 2015 edition for a file outside every package', () => {
    expect(editionOf(workspace, '/elsewhere/lib.rs')).toBe('2015');
  });
});

describe('--fix for Rust', () => {
  it('formats the changed Rust files with the edition of their package from their folder', async () => {
    const repository = topic({ 'src/lib.rs': 'pub  fn a() {}\n', 'notes.md': 'a  b\n' });

    const { result, calls } = await fix(repository);

    expect(result).toEqual({
      fixedFiles: ['src/lib.rs'],
      toolErrors: [],
      notes: ['rustfmt rewrote src/lib.rs'],
    });
    const rustfmt = [
      'rustfmt',
      ['--edition', '2021', '--emit', 'stdout'],
      path.join(repository.root, 'src'),
    ];
    expect(calls.map(({ command, args, cwd, input }) => [command, args, cwd, input])).toEqual([
      [...rustfmt, 'pub  fn a() {}\n'],
      [...rustfmt, 'pub fn a() {}\n'],
    ]);
    expect([read(repository, 'src/lib.rs'), read(repository, 'notes.md')]).toEqual([
      'pub fn a() {}\n',
      'a  b\n',
    ]);
  });

  it('leaves a changed file that cargo fmt does not cover as it is', async () => {
    const repository = topic({
      'src/lib.rs': 'pub  fn a() {}\n',
      'vendor/x/src/lib.rs': 'pub  fn x() {}\n',
    });

    const { result } = await fix(repository);

    expect(result.fixedFiles).toEqual(['src/lib.rs']);
    expect(read(repository, 'vendor/x/src/lib.rs')).toBe('pub  fn x() {}\n');
  });

  it('still formats the changed files of a crate with a syntax error, and no vendored crate', async () => {
    const repository = topic({
      'src/lib.rs': 'pub  fn a() {}\n',
      'src/bad.rs': 'BROKEN\n',
      'vendor/x/Cargo.toml': CARGO_TOML,
      'vendor/x/src/lib.rs': 'pub  fn x() {}\n',
    });

    const { result } = await fix(repository, undefined, { reported: [] });

    expect(result.fixedFiles).toEqual(['src/lib.rs']);
    expect(result.notes).toEqual([
      'rustfmt rewrote src/lib.rs',
      'rustfmt could not parse src/bad.rs',
    ]);
  });

  it('says that --all leaves a crate with a syntax error as it is', async () => {
    const repository = topic({ 'src/lib.rs': 'pub  fn a() {}\n' });

    const { result } = await fix(repository, undefined, {
      reported: [],
      allFiles: true,
      selectedRules: ['rustfmt/format'],
    });

    expect(result.fixedFiles).toEqual([]);
    expect(result.notes).toEqual([
      'cargo fmt lists no file of a crate with a syntax error, so --fix --all left such a crate as it is: fix the error and run it again',
    ]);
  });

  it('names a file rustfmt cannot parse and leaves it as it is', async () => {
    const repository = topic({ 'src/lib.rs': 'pub  fn a() {}\nBROKEN\n' });

    const { result } = await fix(repository);

    expect(result).toEqual({
      fixedFiles: [],
      toolErrors: [],
      notes: ['rustfmt could not parse src/lib.rs'],
    });
  });

  it('reports a rustfmt that fails as a tool error and writes nothing', async () => {
    const repository = topic({ 'src/lib.rs': 'pub  fn a() {}\nCRASH\n' });

    const { result } = await fix(repository);

    expect([
      result.fixedFiles,
      result.toolErrors.map((error) => [fieldOf(error, 'tool'), fieldOf(error, 'rule')]),
    ]).toEqual([[], [['rust-format-fix', 'fix-failed']]]);
    expect(read(repository, 'src/lib.rs')).toBe('pub  fn a() {}\nCRASH\n');
  });

  it('leaves excluded files alone, and runs nothing when no Rust file changed', async () => {
    const excluded = topic({ 'src/lib.rs': 'pub  fn a() {}\n' });
    const unchanged = topic({ 'notes.md': 'a  b\n' });

    const runs = [
      await fix(excluded, { exclude: ['src/**'], conventions: {} }),
      await fix(unchanged),
    ];

    expect(runs.map(({ result, calls }) => [result, calls])).toEqual([
      [{ fixedFiles: [], toolErrors: [], notes: [] }, []],
      [{ fixedFiles: [], toolErrors: [], notes: [] }, []],
    ]);
  });

  it('leaves generated files alone', async () => {
    const repository = topic({
      'src/generated/pbjson.rs': 'pub  fn decode() {}\n',
      'src/flat.rs':
        '// automatically generated by the FlatBuffers compiler, do not modify\npub  fn a() {}\n',
    });

    const { result, calls } = await fix(repository, undefined, {
      reported: ['src/generated/pbjson.rs', 'src/flat.rs'],
    });

    expect([result, calls]).toEqual([{ fixedFiles: [], toolErrors: [], notes: [] }, []]);
    expect(read(repository, 'src/generated/pbjson.rs')).toBe('pub  fn decode() {}\n');
  });
});

describe('--fix --dry-run for Rust', () => {
  it('plans the formatting in the patch and leaves every file as it was', async () => {
    const repository = topic({ 'src/lib.rs': 'pub  fn a() {}\n' });

    const { result } = await fix(repository, undefined, { dryRun: true });

    expect(read(repository, 'src/lib.rs')).toBe('pub  fn a() {}\n');
    expect(result.toolErrors).toEqual([]);
    expect(result.dryRun?.fixes).toEqual([
      { tool: 'rustfmt', safety: 'safe', files: ['src/lib.rs'] },
    ]);
    expect(result.dryRun?.patch.toString('utf8').split('\n')).toEqual([
      'diff --git a/src/lib.rs b/src/lib.rs',
      'index 8e5fec7..82a3da1 100644',
      '--- a/src/lib.rs',
      '+++ b/src/lib.rs',
      '@@ -1 +1 @@',
      '-pub  fn a() {}',
      '+pub fn a() {}',
      '',
    ]);
  });
});

describe('--fix --rule for Rust', () => {
  it('formats nothing when no named rule is the formatter rule', async () => {
    const repository = topic({ 'src/lib.rs': 'pub  fn a() {}\n' });

    const { result, calls } = await fix(repository, undefined, {
      selectedRules: ['clippy/needless_return'],
    });

    expect([result.fixedFiles, calls]).toEqual([[], []]);
    expect(read(repository, 'src/lib.rs')).toBe('pub  fn a() {}\n');
  });

  it('formats the changed files when rustfmt/format is named, and with --all what cargo fmt reports', async () => {
    const files = { 'src/lib.rs': 'pub  fn a() {}\n' };
    const base = { 'src/old.rs': 'pub  fn old() {}\n', 'vendor/x/lib.rs': 'pub  fn x() {}\n' };
    const reported = ['src/lib.rs', 'src/old.rs'];
    const selectedRules = ['rustfmt/format'];
    const changed = topic(files, base);
    const everything = topic(files, base);

    const named = await fix(changed, undefined, { selectedRules });
    const all = await fix(everything, undefined, { selectedRules, reported, allFiles: true });

    expect(named.result.fixedFiles).toEqual(['src/lib.rs']);
    expect(all.result.fixedFiles).toEqual(['src/lib.rs', 'src/old.rs']);
    expect(read(changed, 'src/old.rs')).toBe('pub  fn old() {}\n');
    expect(read(everything, 'src/old.rs')).toBe('pub fn old() {}\n');
    expect(read(everything, 'vendor/x/lib.rs')).toBe('pub  fn x() {}\n');
  });
});
