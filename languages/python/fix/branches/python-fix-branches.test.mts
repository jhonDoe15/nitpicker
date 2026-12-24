import path from 'node:path';
import { describe, expect, it } from 'vitest';
import type { FixInvocation } from '../../../../core/fix/typed/fix-types.mts';
import {
  fixtureGit,
  useGitFixtures,
  writeFiles,
} from '../../../../core/fix/test-support/git-fixtures.mts';
import { directWriter } from '../../../../core/fix/engine/writer.mts';
import { loadLanguages } from '../../../../core/languages/language-table.mts';
import { fixPython } from '../python-fix.mts';
import { formatterOf } from '../python-fix-steps.mts';
import { fakePythonTools } from '../test-support/fake-python-fix.mts';
import type { PythonFixSettings } from '../typed/python-fix-types.mts';

await loadLanguages(['python']);

const { createGitRepository } = useGitFixtures();

function settings(
  changes: Record<string, string>,
  extra: Partial<PythonFixSettings> = {},
): PythonFixSettings {
  const { root } = createGitRepository(
    { 'pyproject.toml': '[project]\nname = "demo"\nversion = "1"\n' },
    { baseRef: 'base' },
  );
  fixtureGit(root, ['checkout', '-q', '-b', 'topic']);
  writeFiles(root, changes);
  return {
    repositoryRoot: root,
    projectRoot: root,
    baseRef: 'base',
    scope: undefined,
    allFiles: false,
    config: {},
    executeFixCommand: fakePythonTools().executeFixCommand,
    writer: directWriter(root),
    ...extra,
  };
}

describe('fixPython with settings it may omit', () => {
  it('does nothing for a change with no Python file and no selected rule', () => {
    expect(fixPython(settings({ 'notes.txt': 'x\n' }))).toEqual({
      fixedFiles: [],
      toolErrors: [],
      notes: [],
    });
  });

  it('formats a changed file without a head policy or preset', () => {
    const outcome = fixPython(settings({ 'a.py': 'x  =  1\n' }));

    expect(outcome).toEqual({
      fixedFiles: ['a.py'],
      toolErrors: [],
      notes: ['ruff format rewrote a.py'],
    });
  });

  it('lints nothing when the selected ruff rule has no Python file', () => {
    const tools = fakePythonTools();

    const outcome = fixPython(
      settings(
        { 'notes.txt': 'x\n' },
        { selectedRules: ['ruff/F401'], executeFixCommand: tools.executeFixCommand },
      ),
    );

    expect([outcome.toolErrors, tools.callsOf('ruff-fix')]).toEqual([[], []]);
  });

  it('reads dependencies and unused ignores only for the rules that need them', () => {
    const tools = fakePythonTools();

    const outcome = fixPython(
      settings(
        { 'a.py': 'x = 1\n' },
        {
          selectedRules: ['dependencies/unused-dependency', 'mypy/unused-ignore'],
          executeFixCommand: tools.executeFixCommand,
        },
      ),
    );

    expect(outcome.fixedFiles).toEqual([]);
    expect(
      tools
        .callsOf('python-probe')
        .flatMap(({ args }) => args.map((arg) => path.basename(arg)))
        .filter((name) => name === 'import-scan.py'),
    ).toEqual(['import-scan.py', 'import-scan.py']);
  });

  it('notes a ruff report that fails with something that is no error', () => {
    const tools = fakePythonTools();
    const executeFixCommand = (call: FixInvocation) => {
      if (call.args.includes('ERA001')) {
        throw 'no ruff';
      }
      return tools.executeFixCommand(call);
    };

    const outcome = fixPython(settings({ 'a.py': 'x = 1\n' }, { executeFixCommand }));

    expect(outcome.notes).toEqual([
      '--fix left ruff/ERA001 as is: ruff could not report it (no ruff)',
    ]);
  });
});

describe('fixPython for unused ignores alone', () => {
  it('asks mypy only when an unused ignore is selected', () => {
    const tools = fakePythonTools();

    const outcome = fixPython(
      settings(
        { 'a.py': 'x = 1\n' },
        { selectedRules: ['mypy/unused-ignore'], executeFixCommand: tools.executeFixCommand },
      ),
    );

    expect(outcome.fixedFiles).toEqual([]);
  });
});

describe('formatterOf', () => {
  it('has no operation for a formatter it does not know', () => {
    expect(formatterOf('yapf')).toEqual({ operation: '', label: '' });
  });
});
