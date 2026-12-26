import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import type { FixInvocation } from '../../../../core/fix/typed/fix-types.mts';
import {
  fixtureGit,
  useGitFixtures,
} from '../../../../core/diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../../../core/diff/git/test-support/fixture-files.mts';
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

const PRINTED_INTERPRETER = { status: 0, stdout: '/usr/bin/python3\n', stderr: '' };
const CLEAN_RUN = { status: 0, stdout: '', stderr: '' };

function gatheringCommands(selectedRules: string[]): string[] {
  const tools = fakePythonTools();
  const executeFixCommand = (call: FixInvocation) => {
    const reply = tools.executeFixCommand(call);
    if (call.args.includes('-c')) {
      return PRINTED_INTERPRETER;
    }
    return path.basename(call.command) === 'mypy' ? CLEAN_RUN : reply;
  };
  fixPython(
    settings(
      { 'a.py': 'x = 1\n' },
      { selectedRules, executeFixCommand, config: { python: { typeChecker: 'mypy' } } },
    ),
  );
  return tools.calls.flatMap(({ command, args }) => {
    if (path.basename(command) === 'mypy') {
      return args.includes('--config-file') ? ['mypy'] : [];
    }
    const request = path.basename(args.at(-1) ?? '');
    return ['import-scan-request.json', 'distribution-scan-request.json'].includes(request)
      ? [request]
      : [];
  });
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

  it('still reads the unused ignores when the dependency scan fails, and reports the failure', () => {
    const source = 'x = 1  # type: ignore\n';
    const tools = fakePythonTools({ sourceFixes: true });
    const executeFixCommand = (call: FixInvocation) => {
      if (call.args.includes('-c')) {
        return PRINTED_INTERPRETER;
      }
      if (path.basename(call.command) === 'mypy') {
        return {
          ...CLEAN_RUN,
          stdout: 'a.py:1: error: Unused "type: ignore" comment  [unused-ignore]\n',
        };
      }
      return call.args.some((arg) => arg.endsWith('distribution-scan.py'))
        ? { status: 3, stdout: '', stderr: 'scan broke' }
        : tools.executeFixCommand(call);
    };
    const request = settings(
      { 'a.py': source },
      {
        selectedRules: ['dependencies/unused-dependency', 'mypy/unused-ignore'],
        executeFixCommand,
        config: { python: { typeChecker: 'mypy' } },
      },
    );

    const outcome = fixPython(request);

    expect(readFileSync(path.join(request.projectRoot, 'a.py'), 'utf8')).toBe('x = 1\n');
    expect(outcome.toolErrors).toEqual([
      {
        tool: 'python-recipe-inputs',
        rule: 'fix-failed',
        snapshot: 'fix',
        message:
          'python exited 3 in the PATH environment:\nscan broke\nSee https://github.com/jhonDoe15/nitpicker/blob/main/docs/troubleshooting.md#fixers-fail',
      },
    ]);
  });

  it('reads dependencies and unused ignores only for the rules that need them', () => {
    expect(gatheringCommands(['dependencies/unused-dependency'])).toEqual([
      'import-scan-request.json',
      'distribution-scan-request.json',
    ]);
    expect(gatheringCommands(['ruff/F401'])).toEqual([]);
  });

  it('notes a ruff report that fails with something that is no error', () => {
    const tools = fakePythonTools();
    const executeFixCommand = (call: FixInvocation) => {
      if (call.args.includes('ERA001')) {
        const failure: unknown = 'no ruff';
        throw failure;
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
    expect(gatheringCommands(['mypy/unused-ignore'])).toEqual(['mypy']);
    expect(gatheringCommands(['dependencies/unused-dependency'])).not.toContain('mypy');
  });
});

describe('formatterOf', () => {
  it('has no operation for a formatter it does not know', () => {
    expect(formatterOf('yapf')).toEqual({ operation: '', label: '', rule: '' });
  });
});
