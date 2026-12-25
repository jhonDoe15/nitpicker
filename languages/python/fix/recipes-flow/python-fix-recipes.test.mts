import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { fixWorkingTree } from '../../../../core/fix/run-fix.mts';
import { fakePythonTools } from '../test-support/fake-python-fix.mts';
import { fixOptions } from '../../../../core/fix/test-support/fix-options.mts';
import {
  fixtureGit,
  useGitFixtures,
} from '../../../../core/diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../../../core/diff/git/test-support/fixture-files.mts';
import { loadLanguages } from '../../../../core/languages/language-table.mts';

await loadLanguages(['python']);

const { createGitRepository } = useGitFixtures();
const PYPROJECT =
  '[project]\nname = "demo"\nversion = "1"\nrequires-python = ">=3.10"\n[tool.pytest.ini_options]\ntestpaths = ["tests"]\n';
const LOADER = [
  'import logging',
  '',
  'log  =  logging.getLogger(__name__)',
  '',
  '',
  'def load(path, name: str | None = None):',
  '    try:',
  '        data = open(path).read()',
  '    except OSError as error:',
  '        log.warning("cannot read %s: %s", path, error)',
  '        raise RuntimeError("unreadable") from None',
  '    label = name or "é"',
  '    return label, data',
  '',
].join('\n');
const TEST_FILE = 'def test_add():\n    assert  1 + 1 == 2\n';

async function fixTopic(
  changes: Record<string, string>,
  selectedRules?: string[],
  fake: { ruffDiagnostics?: (root: string) => string; ruffReportFails?: true } = {},
) {
  const repository = createGitRepository(
    { 'pyproject.toml': PYPROJECT, 'README.md': 'demo\n' },
    { baseRef: 'base' },
  );
  fixtureGit(repository.root, ['checkout', '-q', '-b', 'topic']);
  writeFiles(repository.root, changes);
  const tools = fakePythonTools({ sourceFixes: true, ...fake });
  const result = await fixWorkingTree(
    fixOptions({
      repositoryRoot: repository.root,
      projectRoot: repository.root,
      executeFixCommand: tools.executeFixCommand,
      headPolicy: { exclude: [], conventions: {} },
      config: { preset: 'python' },
      selectedRules,
    }),
  );
  return {
    result,
    tools,
    read: (name: string) => readFileSync(path.join(repository.root, name), 'utf8'),
    exists: (name: string) => existsSync(path.join(repository.root, name)),
  };
}

const EXC_INFO = LOADER.replace('path, error)', 'path, error, exc_info=True)');
const GUARDED = LOADER.replace('name or "é"', 'name if name is not None else "é"');

function squeezed(text: string): string {
  return text.replaceAll(/ {2,}/g, ' ');
}

describe('--fix for Python source recipes', () => {
  it('applies the safe recipe by default and formats last', async () => {
    const { result, tools, read } = await fixTopic({ 'app/load.py': LOADER });

    expect(read('app/load.py')).toBe(squeezed(EXC_INFO));
    expect(result.fixedFindings).toEqual([
      'app/load.py:10 python-rules/catch-log-without-exception (python-exc-info)',
    ]);
    expect(tools.operations()).toEqual([
      'python-probe',
      'python-probe',
      'python-probe',
      'ruff-fix',
      'ruff-format-fix',
    ]);
    expect(tools.callsOf('ruff-fix')[0]?.input).toBe(EXC_INFO);
    expect(tools.callsOf('ruff-format-fix')[0]?.input).toBe(EXC_INFO);
  });

  it('deletes the commented-out lines ruff reports and keeps the sentence above them', async () => {
    const source = 'x = 1\n# Old approach, kept for now.\n# y = compute(x)\n# print(y)\nz = 2\n';
    const { result, read } = await fixTopic({ 'app/a.py': source }, undefined, {
      ruffDiagnostics: (root) =>
        JSON.stringify(
          [3, 4].map((row) => ({
            code: 'ERA001',
            filename: path.join(root, 'app/a.py'),
            location: { row },
          })),
        ),
    });

    expect(read('app/a.py')).toBe('x = 1\n# Old approach, kept for now.\nz = 2\n');
    expect(result.fixedFindings).toEqual(['app/a.py:3 ruff/ERA001 (python-commented-out-code)']);
  });

  it('leaves commented-out code as is and still runs the other recipes when ruff cannot report it', async () => {
    const { result, read } = await fixTopic({ 'app/load.py': LOADER }, undefined, {
      ruffReportFails: true,
    });

    expect(read('app/load.py')).toBe(squeezed(EXC_INFO));
    expect(result.toolErrors).toEqual([]);
    expect(result.notes).toEqual([
      '--fix left ruff/ERA001 as is: ruff could not report it (ruff check exited 2 in the PATH environment:)',
      'ruff format rewrote app/load.py',
    ]);
  });

  it('applies review recipes for the selected rules before ruff and the formatter', async () => {
    const { result, tools, read } = await fixTopic({ 'app/load.py': LOADER }, [
      'python-rules/falsy-default',
    ]);

    expect(read('app/load.py')).toBe(squeezed(GUARDED));
    expect(result.fixedFiles).toEqual(['app/load.py']);
    expect(tools.callsOf('ruff-fix')).toEqual([]);
    expect(tools.callsOf('ruff-format-fix')[0]?.input).toBe(GUARDED);
  });

  it('renames an uncollected test file and formats it under the new name', async () => {
    const { result, tools, read, exists } = await fixTopic({ 'tests/check_math.py': TEST_FILE }, [
      'python-rules/uncollected-tests',
    ]);

    expect([
      exists('tests/check_math.py'),
      read('tests/test_check_math.py'),
      result.fixedFiles,
      tools.callsOf('ruff-format-fix').map(({ args }) => args.at(-2)),
    ]).toEqual([
      false,
      'def test_add():\n assert 1 + 1 == 2\n',
      ['tests/test_check_math.py'],
      ['--stdin-filename=tests/test_check_math.py'],
    ]);
  });

  it('retargets the callers of a forwarding wrapper that sits in a changed file', async () => {
    const { result, read } = await fixTopic(
      {
        'app/__init__.py': '',
        'app/api.py':
          'def _load(path: str) -> str:\n    return path\n\n\ndef load(path: str) -> str:\n    return _load(path)\n',
        'app/use.py': 'from app.api import load\n\n\ndef run() -> str:\n    return load("x")\n',
      },
      ['python-rules/forwarding-wrapper'],
    );

    expect([read('app/api.py'), read('app/use.py'), result.fixedFindings]).toEqual([
      squeezed('def _load(path: str) -> str:\n    return path\n'),
      squeezed('from app.api import _load\n\n\ndef run() -> str:\n    return _load("x")\n'),
      ['app/api.py:5 python-rules/forwarding-wrapper (python-forwarding-wrapper)'],
    ]);
  });
});
