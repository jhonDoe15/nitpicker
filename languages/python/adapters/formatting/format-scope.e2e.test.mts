import { spawnSync } from 'node:child_process';
import { afterEach, describe, expect, it } from 'vitest';
import { createScratch } from '../test-support/scratch.mts';
import { formatCommand } from './format-command.mts';
import { createToolContext } from '../python-tools.mts';
import { formatStdinCommand } from '../../fix/python-fix-commands.mts';

const enabled = process.env['NITPICKER_PYTHON_E2E'] === '1';
const scratch = createScratch();

afterEach(scratch.cleanup);

const FORMATTED = 'x = 1\n';
const UNFORMATTED = 'x  =  1\n';

const PYPROJECT = [
  '[project]',
  'name = "demo"',
  'version = "1"',
  'requires-python = ">=3.9"',
  '[tool.ruff]',
  'extend-exclude = ["generated"]',
  '[tool.black]',
  'extend-exclude = "generated"',
  '',
].join('\n');

function checkFormat(formatter: string, files: Readonly<Record<string, string>>) {
  const root = scratch.write(scratch.directory(), files);
  const [program = '', ...args] = formatCommand({
    project: { formatter, targetVersion: 'py312' },
    conventions: {},
    policyRoot: root,
    projectRoot: root,
    reportRoot: scratch.directory(),
    exclude: [],
  });
  return spawnSync(program, args, { cwd: root, encoding: 'utf8', timeout: 60_000 });
}

describe.skipIf(!enabled)('the formatters isolated from the project config', () => {
  it.each(['ruff', 'black'])(
    'keep ignoring what the project excludes, and still flag other files with %s',
    (formatter) => {
      const files = {
        'pyproject.toml': PYPROJECT,
        'a.py': FORMATTED,
        'generated/api.py': UNFORMATTED,
      };

      expect(checkFormat(formatter, files).status).toBe(0);
      expect(checkFormat(formatter, { ...files, 'b.py': UNFORMATTED }).status).toBe(1);
    },
  );
});

function ruffContext(files: Readonly<Record<string, string>>, optedIn: boolean) {
  const root = scratch.write(scratch.directory(), { 'pyproject.toml': PYPROJECT, ...files });
  return createToolContext({
    projectRoot: root,
    liveRoot: root,
    settings: { formatter: 'ruff' },
    reportRoot: scratch.directory(),
    exclude: ['vendor/**'],
    ...(optedIn ? { toolPrecedence: { ruff: ['project'] } } : {}),
  });
}

describe.skipIf(!enabled)('Ruff format exclusions on supported versions', () => {
  it.each([false, true])(
    'checks with project opt-in %s, preserving both exclusion lists',
    (optedIn) => {
      const files = {
        'a.py': FORMATTED,
        'generated/api.py': UNFORMATTED,
        'vendor/lib.py': UNFORMATTED,
      };
      function check(extra: Readonly<Record<string, string>>) {
        const context = ruffContext({ ...files, ...extra }, optedIn);
        const [program = '', ...args] = formatCommand(context);
        const result = spawnSync(program, args, {
          cwd: context.projectRoot,
          encoding: 'utf8',
          timeout: 60_000,
        });
        return result.status;
      }

      expect(check({})).toBe(0);
      expect(check({ 'b.py': UNFORMATTED })).toBe(1);
    },
  );

  it.each([false, true])(
    'fixes stdin with project opt-in %s, preserving excluded files',
    (optedIn) => {
      const context = ruffContext({}, optedIn);
      const results = ['a.py', 'generated/api.py', 'vendor/lib.py'].map((file) => {
        const [program = '', ...args] = formatStdinCommand(context, file);
        const result = spawnSync(program, args, {
          cwd: context.projectRoot,
          input: UNFORMATTED,
          encoding: 'utf8',
          timeout: 60_000,
        });
        return { status: result.status, stdout: result.stdout, stderr: result.stderr };
      });

      expect(results).toEqual([
        { status: 0, stdout: FORMATTED, stderr: '' },
        { status: 0, stdout: UNFORMATTED, stderr: '' },
        { status: 0, stdout: UNFORMATTED, stderr: '' },
      ]);
    },
  );
});
