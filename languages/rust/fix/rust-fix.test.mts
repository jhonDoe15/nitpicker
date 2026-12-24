import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { editionOf } from './rust-fix.mts';
import { fixWorkingTree } from '../../../core/fix/run-fix.mts';
import { loadLanguages } from '../../../core/languages/language-table.mts';
import { fieldOf } from '../../../shared/values/readers.mts';
import { metadataJson } from '../adapters/test-support/cargo-messages.mts';
import {
  fixtureGit,
  useGitFixtures,
  writeFiles,
} from '../../../core/fix/test-support/git-fixtures.mts';
import type { GitRepository } from '../../../core/fix/test-support/git-fixtures.mts';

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

function fakeRustfmt(root: string) {
  const calls: Invocation[] = [];
  function execute(invocation: Invocation) {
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

function topic(changes: Readonly<Record<string, string>>): GitRepository {
  const repository = createGitRepository(
    { 'Cargo.toml': CARGO_TOML, 'src/lib.rs': 'pub fn a() {}\n' },
    { baseRef: 'base' },
  );
  fixtureGit(repository.root, ['checkout', '-q', '-b', 'topic']);
  writeFiles(repository.root, changes);
  return repository;
}

async function fix(
  repository: GitRepository,
  headPolicy: object = { exclude: [], conventions: {} },
  dryRun = false,
) {
  const tools = fakeRustfmt(repository.root);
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
    dryRun,
    selectedRules: undefined,
    allFiles: false,
    recipes: undefined,
    analyzeFixes: undefined,
    verifyMode: 'narrow',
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
});

describe('--fix --dry-run for Rust', () => {
  it('plans the formatting in the patch and leaves every file as it was', async () => {
    const repository = topic({ 'src/lib.rs': 'pub  fn a() {}\n' });

    const { result } = await fix(repository, undefined, true);

    expect(read(repository, 'src/lib.rs')).toBe('pub  fn a() {}\n');
    expect(result.toolErrors).toEqual([]);
    expect(result.dryRun?.fixes).toEqual([
      { tool: 'rustfmt', safety: 'safe', files: ['src/lib.rs'] },
    ]);
    expect(result.dryRun?.patch.toString('utf8')).toContain('-pub  fn a() {}\n+pub fn a() {}\n');
  });
});
