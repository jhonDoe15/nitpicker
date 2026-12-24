import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import type { SpawnFunction } from '../../../execution/typed/process-types.mts';
import { createScratch } from '../../../test-support/scratch.mts';
import { createToolContext } from '../../../test-support/typed/tool-context.mts';
import { resolvedLint } from '../ruff-settings.mts';

const scratch = createScratch();

afterEach(scratch.cleanup);

function resolve(spawn: SpawnFunction) {
  const projectRoot = scratch.directory();
  const configRoot = scratch.directory();
  const context = createToolContext({
    projectRoot,
    liveRoot: projectRoot,
    reportRoot: scratch.directory(),
    spawn,
  });
  return {
    projectRoot,
    configRoot,
    settings: () => resolvedLint(context, { file: 'ruff.toml', configRoot, preview: true }),
  };
}

const answering =
  (output: (configRoot: string) => string): SpawnFunction =>
  (_command, _args, { cwd = '' }) => ({ status: 0, stdout: output(cwd), stderr: '' });

function ignore(absolute: string, basename: string, { negated = false, codes = 'F401' } = {}) {
  return [
    `absolute_matcher = ${JSON.stringify(absolute)}`,
    `basename_matcher = ${JSON.stringify(basename)}`,
    `negated = ${String(negated)}`,
    `data = [\n\tunused-import (${codes}),\n]`,
  ].join('\n');
}

describe('the lint settings ruff resolves', () => {
  it('lists the enabled codes and the per-file ignores, path patterns moved into the snapshot', () => {
    const { projectRoot, settings } = resolve(
      answering((configRoot) =>
        [
          'Resolved settings',
          'linter.rules.enabled = [',
          '\tunused-import (F401),',
          '\tline-too-long (E501),',
          ']',
          'linter.per_file_ignores = {',
          ignore(path.join(configRoot, 'conftest.py'), 'conftest.py'),
          ignore(path.join(configRoot, 'tests/*.py'), 'tests/*.py', { negated: true }),
          ignore('/elsewhere/*.py', '../*.py', { codes: 'E501' }),
          '}',
          '',
        ].join('\n'),
      ),
    );

    expect(settings()).toEqual({
      enabled: new Set(['F401', 'E501']),
      perFileIgnores: [
        { pattern: 'conftest.py', codes: ['F401'] },
        { pattern: `!${path.join(projectRoot, 'tests/*.py')}`, codes: ['F401'] },
        { pattern: '/elsewhere/*.py', codes: ['E501'] },
      ],
    });
  });

  it('reads empty lists', () => {
    const { settings } = resolve(
      answering(() => '\nlinter.rules.enabled = []\nlinter.per_file_ignores = {}\n'),
    );

    expect(settings()).toEqual({ enabled: new Set(), perFileIgnores: [] });
  });

  const failed = { status: 1, stdout: '', stderr: ' boom\n' };
  const silent = { ...failed, status: null };
  Reflect.set(silent, 'stderr', undefined);

  it.each([
    ['ruff fails', () => failed, 'boom'],
    ['ruff cannot start', () => ({ ...silent, error: { message: 'no ruff' } }), 'no ruff'],
    ['ruff says nothing at all', () => silent, ''],
    ['the output has no settings', () => ({ ...failed, status: 0, stderr: '' }), ''],
    [
      'the list of codes never ends',
      () => ({ status: 0, stdout: '\nlinter.rules.enabled = [\n', stderr: 'cut' }),
      'cut',
    ],
  ])('fails when %s', (_, spawn, reason) => {
    const { settings } = resolve(spawn);

    expect(settings).toThrow(
      new Error(
        `ruff could not resolve the lint settings of ruff.toml (ruff check --show-settings --config): ${reason}`,
      ),
    );
  });
});
