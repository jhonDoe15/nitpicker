import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { fixWorkingTree } from '../../../core/fix/run-fix.mts';
import { fieldOf } from '../../../shared/values/readers.mts';
import { FAKE_GOFMT, fakeGoFormat } from './test-support/fake-go-format.mts';
import { fixtureGit, useGitFixtures } from '../../../core/diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../../core/diff/git/test-support/fixture-files.mts';
import type { GitRepository } from '../../../core/diff/git/test-support/git-repository.mts';
import { loadLanguages } from '../../../core/languages/language-table.mts';

await loadLanguages(['go']);

const { createGitRepository, temporaryRoot } = useGitFixtures();
const GO_MOD = 'module example.com/shop\n\ngo 1.24\n';

function topic(base: Readonly<Record<string, string>>, changes: Readonly<Record<string, string>>) {
  const repository = createGitRepository({ 'go.mod': GO_MOD, ...base }, { baseRef: 'base' });
  fixtureGit(repository.root, ['checkout', '-q', '-b', 'topic']);
  writeFiles(repository.root, changes);
  return repository;
}

async function fix(
  repository: GitRepository,
  tools: ReturnType<typeof fakeGoFormat>,
  headPolicy: object = {},
  options: { dryRun?: boolean; allFiles?: boolean; selectedRules?: readonly string[] } = {},
) {
  return fixWorkingTree({
    repositoryRoot: repository.root,
    projectRoot: repository.root,
    baseRef: 'base',
    executeFixCommand: tools.executeFixCommand,
    spawnEnvironment: { XDG_CACHE_HOME: temporaryRoot('nitpicker-go-fix-cache-') },
    headPolicy: { exclude: [], conventions: {}, ...headPolicy },
    config: { preset: 'go' },
    scope: undefined,
    environment: {},
    dryRun: false,
    selectedRules: undefined,
    allFiles: false,
    recipes: undefined,
    analyzeFixes: undefined,
    verifyMode: 'narrow',
    ...options,
  });
}

function read(repository: GitRepository, name: string) {
  return readFileSync(path.join(repository.root, name), 'utf8');
}

describe('--fix for Go', () => {
  it('formats the changed Go files and leaves a file unformatted on the base as it is', async () => {
    const repository = topic(
      { 'a.go': 'package a\n', 'legacy.go': 'package  a\n', 'same.go': 'package  a\n' },
      {
        'a.go': 'package  a\n',
        'legacy.go': 'package  a\n\nvar  x = 1\n',
        'b/b.go': 'package  b\n',
      },
    );
    const tools = fakeGoFormat();

    const result = await fix(repository, tools);

    expect(result).toEqual({
      fixedFiles: ['a.go', 'b/b.go'],
      toolErrors: [],
      notes: [
        'gofmt rewrote a.go, b/b.go',
        'gofmt left legacy.go as is: already unformatted before your change',
      ],
    });
    expect(
      ['a.go', 'b/b.go', 'legacy.go', 'same.go'].map((name) => read(repository, name)),
    ).toEqual(['package a\n', 'package b\n', 'package  a\n\nvar  x = 1\n', 'package  a\n']);
  });
  it(
    'runs the formatter from the project root through standard input, ' +
      'goimports with the file as its source',
    async () => {
      const repository = topic(
        { 'go.mod': `${GO_MOD}\ntool golang.org/x/tools/cmd/goimports\n` },
        { 'b/b.go': 'package  b\n' },
      );
      const tools = fakeGoFormat();

      await fix(repository, tools);

      expect(
        tools
          .formatterCalls()
          .map(({ command, args, cwd, input }) => ({ command, args, cwd, input })),
      ).toEqual([
        {
          command: 'go',
          args: [
            'tool',
            'golang.org/x/tools/cmd/goimports',
            '-srcdir',
            path.join(repository.root, 'b/b.go'),
          ],
          cwd: repository.root,
          input: 'package  b\n',
        },
      ]);
    },
  );
  it('writes the formatter output with its own line endings, as the format check expects', async () => {
    const repository = topic({}, { 'a.go': 'package a\r\n' });

    const result = await fix(repository, fakeGoFormat());

    expect([result.fixedFiles, read(repository, 'a.go')]).toEqual([['a.go'], 'package a\n']);
  });
  it('names a file the formatter cannot parse and leaves it as it is', async () => {
    const repository = topic({}, { 'a.go': 'package  a\nBROKEN\n' });

    const result = await fix(repository, fakeGoFormat());

    expect(result).toEqual({
      fixedFiles: [],
      toolErrors: [],
      notes: ['gofmt could not parse a.go'],
    });
  });
  it('reports a formatter that fails as a tool error and writes nothing', async () => {
    const repository = topic({}, { 'a.go': 'package  a\n' });
    const tools = fakeGoFormat({
      formatterReply: { status: 1, stdout: '', stderr: 'gofmt broke' },
    });

    const result = await fix(repository, tools);

    expect([
      result.fixedFiles,
      result.toolErrors.map((error) => [fieldOf(error, 'tool'), fieldOf(error, 'rule')]),
    ]).toEqual([[], [['go-format-fix', 'fix-failed']]]);
    expect(fieldOf(result.toolErrors[0], 'message')).toBe(
      `${FAKE_GOFMT} exited 1:\ngofmt broke\nSee https://github.com/jhonDoe15/nitpicker/blob/main/docs/troubleshooting.md#fixers-fail`,
    );
    expect(read(repository, 'a.go')).toBe('package  a\n');
  });
  it('leaves generated, excluded and non-Go files to themselves', async () => {
    const repository = topic(
      {},
      {
        'gen.go': '// Code generated by stringer. DO NOT EDIT.\n\npackage  a\n',
        'vendor/v.go': 'package  v\n',
        'notes.md': 'a  b\n',
      },
    );
    const tools = fakeGoFormat();

    const result = await fix(repository, tools, { exclude: ['vendor/**'] });

    expect([result, tools.formatterCalls()]).toEqual([
      { fixedFiles: [], toolErrors: [], notes: [] },
      [],
    ]);
  });
});

describe('--fix for Go outside the checked files', () => {
  it('leaves a changed vendored file as it is', async () => {
    const repository = topic({}, { 'vendor/x/x.go': 'package  x\n' });

    const result = await fix(repository, fakeGoFormat());

    expect(result.fixedFiles).toEqual([]);
    expect(read(repository, 'vendor/x/x.go')).toBe('package  x\n');
  });
});

describe('--fix for Go with a formatter that fails', () => {
  it('reports an exit status that is not a syntax error', async () => {
    const repository = topic({}, { 'a.go': 'package  a\n' });
    const tools = fakeGoFormat({ formatterReply: { status: 2, stdout: '', stderr: 'bad flag' } });

    const result = await fix(repository, tools, { tools: { gofmt: { precedence: ['project'] } } });

    expect(result.toolErrors).toHaveLength(1);
  });

  it('runs no later formatter on a file an earlier one cannot parse', async () => {
    const goMod = `${GO_MOD}\ntool (\n\tmvdan.cc/gofumpt\n\tgolang.org/x/tools/cmd/goimports\n)\n`;
    const repository = topic({ 'go.mod': goMod }, { 'a.go': 'package  a\nBROKEN\n' });
    const tools = fakeGoFormat();

    const result = await fix(repository, tools, { tools: { gofmt: { precedence: 'project' } } });

    expect([result.fixedFiles, tools.formatterCalls()]).toEqual([[], [expect.anything()]]);
  });
});

describe('--fix --dry-run for Go', () => {
  it('plans the formatting in the patch and leaves every file as it was', async () => {
    const repository = topic({ 'a.go': 'package a\n' }, { 'a.go': 'package  a\n' });

    const { dryRun, toolErrors } = await fix(repository, fakeGoFormat(), {}, { dryRun: true });

    expect(read(repository, 'a.go')).toBe('package  a\n');
    expect(toolErrors).toEqual([]);
    expect(dryRun?.fixes).toEqual([{ tool: 'gofmt', safety: 'safe', files: ['a.go'] }]);
    expect(dryRun?.patch.toString('utf8').split('\n')).toEqual([
      'diff --git a/a.go b/a.go',
      'index c4d2799..2a93cde 100644',
      '--- a/a.go',
      '+++ b/a.go',
      '@@ -1 +1 @@',
      '-package  a',
      '+package a',
      '',
    ]);
  });
});

describe('--fix --rule for Go', () => {
  it('formats nothing when no named rule is a formatter rule', async () => {
    const repository = topic({}, { 'a.go': 'package  a\n' });
    const tools = fakeGoFormat();

    const result = await fix(repository, tools, {}, { selectedRules: ['errcheck/unchecked'] });

    expect([result.fixedFiles, tools.formatterCalls()]).toEqual([[], []]);
    expect(read(repository, 'a.go')).toBe('package  a\n');
  });

  it('formats the changed files when the rule of the project formatter is named', async () => {
    const repository = topic({ 'old.go': 'package  a\n' }, { 'a.go': 'package  a\n' });

    const named = await fix(repository, fakeGoFormat(), {}, { selectedRules: ['gofmt/format'] });

    expect(named.fixedFiles).toEqual(['a.go']);
    expect(read(repository, 'old.go')).toBe('package  a\n');
  });

  it('formats nothing when the named formatter is not the one of the project', async () => {
    const repository = topic({}, { 'a.go': 'package  a\n' });

    const result = await fix(repository, fakeGoFormat(), {}, { selectedRules: ['gofumpt/format'] });

    expect(result.fixedFiles).toEqual([]);
    expect(read(repository, 'a.go')).toBe('package  a\n');
  });

  it('formats every file the format check covers with --all, and no other', async () => {
    const unchecked = {
      'vendor/x/x.go': 'package  x\n',
      'testdata/golden.go': 'package  golden\n',
      '_old/o.go': 'package  o\n',
      '.hidden.go': 'package  a\n',
      'nested/go.mod': GO_MOD,
      'nested/deep/n.go': 'package  n\n',
    };
    const repository = topic(
      { 'old.go': 'package  a\n', ...unchecked },
      { 'a.go': 'package  a\n' },
    );

    const result = await fix(
      repository,
      fakeGoFormat(),
      {},
      { selectedRules: ['gofmt/format'], allFiles: true },
    );

    expect(result.fixedFiles).toEqual(['a.go', 'old.go']);
    expect(read(repository, 'old.go')).toBe('package a\n');
  });
});
