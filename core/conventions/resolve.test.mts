import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { fixtureGit, useGitFixtures } from '../diff/git/test-support/git-repository.mts';
import { writeFiles } from '../diff/git/test-support/fixture-files.mts';
import { describeConfigOverrides } from '../configuration/config.mts';
import { validateConfig } from '../configuration/validate.mts';
import { resolveComparison } from '../diff/git/repository/git.mts';
import { resolveHeadPolicy as untypedHeadPolicy } from '../../languages/typescript/preset/head-policy.mts';
import type { NitpickerConfig } from '../../shared/values/config-types.mts';
import { comparisonPolicy, publishHeadPolicy, snapshotPolicy } from './resolve.mts';
import { loadLanguages } from '../languages/language-table.mts';

await loadLanguages(['java', 'python', 'go', 'rust']);

const { createGitRepository } = useGitFixtures();

const twoSpaces = 'class A {\n  void a() {\n    run();\n  }\n}\n';
const fourSpaces = 'class B {\n    void b() {\n        run();\n    }\n}\n';

const resolveHeadPolicy: (config: NitpickerConfig, root: string) => unknown = untypedHeadPolicy;

// Files with no wrapped call give no formatter vote and no width: no formatter, and 120 columns.
const NO_FORMATTER = { 'java.formatter': 'none', 'java.lineLength': '120' };
const UNCLEAR_FORMATTER =
  '  Java formatter: no Java formatter runs (from the Java files: no formatter is declared and the vote is not clear (no file votes; a formatter needs 75% of at least 10); pin "conventions.java.formatter" to "google" or "palantir" to check one)\n';
const defaultWidth = (files: number) =>
  `  Java line length: 120 columns (from nitpicker's default with no formatter: no clear width in ${String(files)} measured files; pin "conventions.java.lineLength" to change it)\n`;

type Files = Readonly<Record<string, string>>;

function commitBranch(root: string, files: Files) {
  fixtureGit(root, ['checkout', '-q', '-b', 'feature']);
  writeFiles(root, files);
  fixtureGit(root, ['add', '-A']);
  fixtureGit(root, ['-c', 'commit.gpgsign=false', 'commit', '-q', '-m', 'feature']);
}

type Output = ReturnType<typeof output>;

function output() {
  const chunks: string[] = [];
  return { write: (chunk: string) => chunks.push(chunk), text: () => chunks.join('') };
}

function runOf(config: NitpickerConfig, currentProjectRoot: string, stdout: Output = output()) {
  return {
    config,
    currentProjectRoot,
    headPolicy: resolveHeadPolicy(config, currentProjectRoot),
    stdout,
  };
}

function compare(
  repositoryRoot: string,
  config: NitpickerConfig,
  { projectRoot = repositoryRoot, stdout }: { projectRoot?: string; stdout?: Output } = {},
) {
  return comparisonPolicy(
    { ...runOf(config, projectRoot, stdout), repositoryRoot, base: { baseRef: 'main' } },
    resolveComparison,
  );
}

describe('conventions in the head policy', () => {
  it('measures the merge base, so a branch cannot flip the style', () => {
    const { root } = createGitRepository({ 'src/A.java': fourSpaces, 'src/B.java': fourSpaces });
    commitBranch(root, {
      'src/C.java': twoSpaces,
      'src/D.java': twoSpaces,
      'src/E.java': twoSpaces,
    });
    const stdout = output();

    const policy = compare(root, { preset: 'java' }, { stdout });

    expect(policy['conventions']).toEqual({ ...NO_FORMATTER, 'java.indentation': '4' });
    expect(stdout.text()).toBe(
      "Following this project's conventions:\n" +
        UNCLEAR_FORMATTER +
        '  Java indentation: 4 spaces (used by 2 of 2 measured files)\n' +
        defaultWidth(2),
    );
  });

  it('measures the working tree when the base has nothing to measure, and for --all', () => {
    const { root } = createGitRepository({ 'README.md': 'x\n' });
    commitBranch(root, { 'src/C.java': twoSpaces });
    writeFiles(root, { 'src/D.java': fourSpaces, 'src/E.java': fourSpaces });

    const atBase = compare(root, { preset: 'java' });
    const snapshot = snapshotPolicy(runOf({ preset: 'java' }, root));

    expect(atBase['conventions']).toEqual({ ...NO_FORMATTER, 'java.indentation': '4' });
    expect(snapshot['conventions']).toEqual({ ...NO_FORMATTER, 'java.indentation': '4' });
  });

  it('keeps the default indentation when the base has files that give no evidence', () => {
    const { root } = createGitRepository({ 'src/A.java': 'interface A {}\n' });
    commitBranch(root, { 'src/C.java': fourSpaces });

    expect(compare(root, { preset: 'java' })['conventions']).toEqual(NO_FORMATTER);
  });

  it('measures only the analyzed project and leaves excluded paths out', () => {
    const { root } = createGitRepository({
      'service/src/A.java': fourSpaces,
      'service/legacy/L1.java': twoSpaces,
      'service/legacy/L2.java': twoSpaces,
      'service/generated/G1.java': twoSpaces,
      'service/build/B1.java': twoSpaces,
      'service/build/B2.java': twoSpaces,
      'service/target/T1.java': twoSpaces,
      'other/X.java': twoSpaces,
      'other/Y.java': twoSpaces,
    });

    const policy = compare(
      root,
      { preset: 'java', exclude: ['legacy/**'] },
      { projectRoot: path.join(root, 'service') },
    );

    expect(policy['conventions']).toEqual({ ...NO_FORMATTER, 'java.indentation': '4' });
  });

  it('keeps a pin and carries only choices that differ from the preset default', () => {
    const { root } = createGitRepository({ 'src/A.java': twoSpaces });
    const stdout = output();

    expect(
      compare(root, { preset: 'java', conventions: { 'java.indentation': '4' } })['conventions'],
    ).toEqual({ ...NO_FORMATTER, 'java.indentation': '4' });
    expect(
      compare(root, { preset: 'java', conventions: { 'java.formatter': 'google' } }, { stdout }),
    ).not.toHaveProperty('conventions');
    expect(stdout.text()).toBe('');
    expect(compare(root, { preset: 'python' })).not.toHaveProperty('conventions');
  });

  it('measures the published commit for cache publish', () => {
    const { root } = createGitRepository({ 'src/A.java': fourSpaces });
    writeFiles(root, { 'src/B.java': twoSpaces, 'src/C.java': twoSpaces });

    expect(publishHeadPolicy({ preset: 'java' }, root)['conventions']).toEqual({
      ...NO_FORMATTER,
      'java.indentation': '4',
    });
  });
});

describe('reading the measured files', () => {
  it('skips files too large to measure and keeps names with newlines apart', () => {
    const { root } = createGitRepository({
      'src/Generated.java': `class G {\n  ${'int a;\n  '.repeat(80_000)}}\n`,
      'src/new\nline.java': fourSpaces,
      'src/B.java': fourSpaces,
      'src/C.java': twoSpaces,
    });
    const stdout = output();

    compare(root, { preset: 'java' }, { stdout });

    expect(stdout.text()).toBe(
      "Following this project's conventions:\n" +
        UNCLEAR_FORMATTER +
        '  Java indentation: 4 spaces (used by 2 of 3 measured files)\n' +
        defaultWidth(3),
    );
  });

  it('follows wildcard imports in main code and static wildcards in tests apart', () => {
    const main = (name: string) => `package a;\n\nimport b.*;\n\nclass ${name} {}\n`;
    const test = (name: string) =>
      `package a;\n\nimport static org.assertj.core.api.Assertions.*;\nimport b.C;\n\nclass ${name} {}\n`;
    const { root } = createGitRepository({
      'src/main/java/A.java': main('A'),
      'src/main/java/B.java': main('B'),
      'src/test/java/ATest.java': test('ATest'),
    });
    const stdout = output();

    const policy = compare(root, { preset: 'java' }, { stdout });

    expect(policy['conventions']).toEqual({
      ...NO_FORMATTER,
      'java.wildcardImports': 'wildcard',
      'java.testStaticImports': 'wildcard',
    });
    expect(stdout.text()).toBe(
      "Following this project's conventions:\n" +
        UNCLEAR_FORMATTER +
        defaultWidth(3) +
        '  Java imports: wildcards allowed (used by 2 of 3 measured files)\n' +
        '  Java static imports in tests: wildcards allowed (used by 1 of 1 measured files)\n',
    );
  });

  it.each([
    [2, 3],
    [3, 3],
    [3, 2],
  ])('allows both import forms when %i files use wildcards and %i do not', (wildcards, named) => {
    const { root } = createGitRepository(
      Object.fromEntries(
        Array.from({ length: wildcards + named }, (_, index) => [
          `src/main/java/C${String(index)}.java`,
          `import a.${index < wildcards ? '*' : 'B'};\n\nclass C${String(index)} {}\n`,
        ]),
      ),
    );

    const { conventions } = compare(root, { preset: 'java' });

    expect(conventions).toHaveProperty(['java.wildcardImports'], 'wildcard');
  });

  it('prints that the import forms are mixed', () => {
    const { root } = createGitRepository({
      'src/main/java/A.java': 'import a.*;\n\nclass A {}\n',
      'src/main/java/B.java': 'import a.C;\n\nclass B {}\n',
    });
    const stdout = output();

    compare(root, { preset: 'java' }, { stdout });

    const printed = stdout.text().split('\n');
    expect(printed.filter((line) => line.includes('Java imports'))).toEqual([
      '  Java imports: wildcards allowed (the 2 measured files mix the forms)',
    ]);
  });

  it('needs no git when every convention is pinned', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-no-git-'));
    try {
      const conventions = {
        'java.formatter': 'palantir',
        'java.indentation': '4',
        'java.lineLength': '120',
        'java.wildcardImports': 'wildcard',
        'java.testStaticImports': 'wildcard',
        'java.assertionHelpers': ['checkHelper'],
      };

      expect(snapshotPolicy(runOf({ preset: 'java', conventions }, root))['conventions']).toEqual(
        conventions,
      );
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });
});

describe('conventions of the Python and Kotlin presets', () => {
  const singleQuoted = "a = 'a'\nb = 'b'\nc = 'c'\ndef f():\n  return 'd'\n";
  const wildcardKotlin = 'package a\n\nimport b.*\n\nclass A {\n  fun f() {\n    run()\n  }\n}\n';

  it('follows the single quotes and two spaces of Python files', () => {
    const { root } = createGitRepository({ 'a.py': singleQuoted, 'pkg/b.py': singleQuoted });
    const stdout = output();

    const policy = compare(root, { preset: 'python' }, { stdout });

    expect(policy['conventions']).toEqual({ 'python.quotes': 'single', 'python.indentation': '2' });
    expect(stdout.text()).toBe(
      "Following this project's conventions:\n" +
        '  Python quotes: single quotes (used by 2 of 2 measured files)\n' +
        '  Python indentation: 2 spaces (used by 2 of 2 measured files)\n' +
        `Format with ruff: ruff format --isolated --target-version py38 --line-length 88 --config 'format.quote-style = "single"' --config 'indent-width = 2' .\n`,
    );
  });

  it('follows the wildcard imports and two spaces of Kotlin files, and lets a pin win', () => {
    const { root } = createGitRepository({
      'build.gradle.kts': 'plugins { id("org.jlleitschuh.gradle.ktlint") }',
      'src/A.kt': wildcardKotlin,
      'src/B.kt': wildcardKotlin,
    });

    expect(compare(root, { preset: 'kotlin' })['conventions']).toEqual({
      'kotlin.indentation': '2',
      'kotlin.wildcardImports': 'wildcard',
    });
    expect(
      compare(root, { preset: 'kotlin', conventions: { 'kotlin.indentation': '4' } })[
        'conventions'
      ],
    ).toEqual({ 'kotlin.indentation': '4', 'kotlin.wildcardImports': 'wildcard' });
  });
});

describe('conventions config key', () => {
  it('pins only the conventions the preset has', () => {
    const config = { preset: 'java', conventions: { 'java.indentation': '4' } };

    expect(validateConfig(config)).toEqual(config);
    expect(validateConfig({ ...config, preset: 'kotlin' })).toEqual({
      ...config,
      preset: 'kotlin',
    });
    expect(describeConfigOverrides(config)).toEqual([
      'preset: "java"',
      'conventions: {"java.indentation":"4"}',
    ]);
    expect(() =>
      validateConfig({ preset: 'python', conventions: { 'java.indentation': '4' } }),
    ).toThrow(
      'unknown convention "java.indentation". Allowed conventions: python.quotes, python.lineLength, python.indentation',
    );
    expect(() => validateConfig({ conventions: { 'java.indentation': '4' } })).toThrow(
      /Allowed conventions: prettier\.quotes, prettier\.semicolons/,
    );
    expect(() =>
      validateConfig({ preset: 'java', conventions: { 'java.indentation': 'tabs' } }),
    ).toThrow('"conventions.java.indentation" must be one of: "2", "4"');
  });
});

describe('conventions with what the head policy and the project say', () => {
  it('leaves out the files the head policy excludes', () => {
    const { root } = createGitRepository({
      'src/A.java': fourSpaces,
      'legacy/L1.java': twoSpaces,
      'legacy/L2.java': twoSpaces,
    });
    const run = runOf({ preset: 'java' }, root);

    const policy = snapshotPolicy({
      ...run,
      headPolicy: { layout: { excludedGlobs: ['legacy/**'] } },
    });

    expect(policy['conventions']).toEqual({ ...NO_FORMATTER, 'java.indentation': '4' });
  });

  it('names no override for a pin that the project says too', () => {
    const { root } = createGitRepository({ 'a.py': 'a = 1\n', 'ruff.toml': 'indent-width = 2\n' });
    const stdout = output();
    const config: NitpickerConfig = {
      preset: 'python',
      conventions: { 'python.indentation': '2' },
      tools: { ruff: { precedence: ['project', 'nitpicker'] } },
    };

    const policy = snapshotPolicy(runOf(config, root, stdout));

    expect([policy['conventions'], stdout.text()]).toEqual([
      { 'python.indentation': '2' },
      "Following this project's conventions:\n" +
        '  Python indentation: 2 spaces (from your ruff config)\n' +
        'Format with ruff: ruff format --config ruff.toml --target-version py38 --line-length 88 ' +
        `--config 'format.quote-style = "double"' .\n`,
    ]);
  });

  it('returns the policy it was given, or none, where the preset has no conventions', () => {
    const { root } = createGitRepository({ 'src/lib.rs': 'fn a() {}\n' });
    const run = runOf({ preset: 'rust' }, root);

    expect(snapshotPolicy({ ...run, headPolicy: undefined })).toEqual({});
  });
});
