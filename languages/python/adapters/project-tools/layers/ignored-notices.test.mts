import { afterEach, describe, expect, it } from 'vitest';
import type { NitpickerConfig } from '../../../../../shared/values/config-types.mts';
import { createScratch } from '../../test-support/scratch.mts';
import { ignoredProjectToolNotices } from '../ignored-notices.mts';

const scratch = createScratch();

afterEach(scratch.cleanup);

function notices(files: Readonly<Record<string, string>>, config: NitpickerConfig = {}) {
  const projectRoot = scratch.write(scratch.directory(), files);
  return ignoredProjectToolNotices({ config, projectRoot });
}

const ignored = (label: string, tool: string) =>
  `Ignoring ${label}; opt in with "tools": { "${tool}": { "precedence": ["project", "nitpicker"] } }`;

const typeChecker = (checker: string) => ({ python: { typeChecker: checker } });

const PYPROJECT = [
  '[tool.pyright]',
  'strict = []',
  '[tool.mypy]',
  'strict = true',
  '[tool.mutmut]',
  'debug = true',
  '[tool.coverage.run]',
  'timid = true',
  '',
].join('\n');

const listed = (...tools: string[]) =>
  Object.fromEntries(tools.map((tool) => [tool, { precedence: ['project'] }]));

describe('the notices about project tool configs nitpicker ignores', () => {
  it('are empty for a project without any tool config', () => {
    expect(notices({})).toEqual([]);
  });

  it('name each pyproject.toml table that is not opted into', () => {
    expect(notices({ 'pyproject.toml': PYPROJECT }, typeChecker('pyright'))).toEqual(
      [
        ['[tool.pyright] in pyproject.toml except its environment keys', 'pyright'],
        ['[tool.mutmut] in pyproject.toml except also_copy and its process options', 'mutmut'],
        [
          '[tool.coverage] in pyproject.toml except concurrency, patch and plugins, which the run needs',
          'coverage',
        ],
      ].map(([label = '', tool = '']) => ignored(label, tool)),
    );
  });

  it.each([
    ['pyproject.toml', '[tool.mypy]\nstrict = true\n', '[tool.mypy] in pyproject.toml'],
    ['setup.cfg', '[mypy]\nstrict = true\n', '[mypy] in setup.cfg'],
    ['mypy.ini', '[mypy]\nstrict = true\n', 'mypy.ini'],
  ])('name the mypy config in %s', (file, text, label) => {
    expect(notices({ [file]: text }, typeChecker('mypy'))).toEqual([
      ignored(`${label} except its environment keys`, 'mypy'),
    ]);
  });

  it('name the mutmut section of setup.cfg', () => {
    expect(notices({ 'setup.cfg': '[mutmut]\ndebug = true\n' })).toEqual([
      ignored('[mutmut] in setup.cfg except also_copy and its process options', 'mutmut'),
    ]);
  });

  it.each([
    ['the tools are opted into', { tools: listed('pyright', 'mutmut', 'coverage') }],
    [
      'mutation and the tools that remain are switched off',
      { disable: ['mutation'], tools: listed('pyright', 'coverage') },
    ],
  ])('say nothing when %s', (_, config) => {
    expect(
      notices({ 'pyproject.toml': PYPROJECT }, { ...config, ...typeChecker('pyright') }),
    ).toEqual([]);
  });

  it('say nothing about settings the run carries over anyway', () => {
    const carried = '[tool.mutmut]\nalso_copy = []\n[tool.coverage.run]\nplugins = ["a"]\n';

    expect(notices({ 'pyproject.toml': carried })).toEqual([]);
  });

  it('are dropped as a whole when a config cannot be read', () => {
    expect(notices({ 'pyproject.toml': '[tool.mutmut\n' })).toEqual([]);
  });
});
