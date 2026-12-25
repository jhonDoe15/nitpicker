import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { fixWorkingTree } from '../../../../core/fix/run-fix.mts';
import { fixOptions } from '../../../../core/fix/test-support/fix-options.mts';
import {
  fixtureGit,
  useGitFixtures,
} from '../../../../core/diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../../../core/diff/git/test-support/fixture-files.mts';
import { loadLanguages } from '../../../../core/languages/language-table.mts';
import { fakePythonTools } from '../test-support/fake-python-fix.mts';

await loadLanguages(['python']);

const { createGitRepository } = useGitFixtures();
const PYPROJECT = '[project]\nname = "demo"\nversion = "1"\nrequires-python = ">=3.9"\n';

function toolsReporting(reported: string) {
  const { executeFixCommand } = fakePythonTools();
  return (invocation: Parameters<typeof executeFixCommand>[0]) =>
    invocation.args.includes('--check')
      ? { status: 1, stdout: reported, stderr: '' }
      : executeFixCommand(invocation);
}

async function fixedFiles(rule: string, { formatter = 'ruff', allFiles = false } = {}) {
  const repository = createGitRepository(
    { 'pyproject.toml': PYPROJECT, 'old.py': 'o  =  1\n' },
    { baseRef: 'base' },
  );
  fixtureGit(repository.root, ['checkout', '-q', '-b', 'topic']);
  writeFiles(repository.root, { 'new.py': 'n  =  1\n' });
  const result = await fixWorkingTree({
    ...fixOptions({
      repositoryRoot: repository.root,
      projectRoot: repository.root,
      executeFixCommand: toolsReporting('--- old.py\n+++ old.py\n'),
      headPolicy: { exclude: [], conventions: {} },
      config: { preset: 'python', python: { formatter } },
    }),
    selectedRules: [rule],
    allFiles,
  });
  return {
    files: result.fixedFiles,
    old: readFileSync(path.join(repository.root, 'old.py'), 'utf8'),
  };
}

describe('--fix --rule with the rule of a Python formatter', () => {
  it('formats the changed files when the formatter of the project is named', async () => {
    const untouched = { files: ['new.py'], old: 'o  =  1\n' };

    expect(await fixedFiles('ruff-format/format')).toEqual(untouched);
    expect(await fixedFiles('black/format', { formatter: 'black' })).toEqual(untouched);
  });

  it('formats the files the format check reports with --all', async () => {
    expect(await fixedFiles('ruff-format/format', { allFiles: true })).toEqual({
      files: ['old.py'],
      old: 'o = 1\n',
    });
  });

  it('formats nothing when another formatter is named', async () => {
    expect((await fixedFiles('black/format')).files).toEqual([]);
  });
});
