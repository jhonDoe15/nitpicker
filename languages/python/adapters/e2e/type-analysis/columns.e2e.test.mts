import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { commitBranch, gate, useRepositories } from '../test-support/python-e2e-support.mts';
import { loadLanguages } from '../../../../../core/languages/language-table.mts';

await loadLanguages(['python']);

const { fixtureRepository, removeRepositories } = useRepositories();

const pythonE2eEnabled = process.env['NITPICKER_PYTHON_E2E'] === '1';

const RULES = new Set(['ruff/F821', 'mypy/name-defined']);
const LINE = 'LABEL = "é😀"; VALUE: int = undefined_name';
const ASCII_LINE = 'COUNT: int = missing_name';
const MYPY_CONFIG = {
  'nitpicker.config.json':
    '{ "preset": "python", "disable": ["mutation"], "python": { "typeChecker": "mypy" } }\n',
};
const IN_CI = {
  environment: {
    CI: 'true',
  },
};

describe.skipIf(!pythonE2eEnabled)('Python finding columns end to end', () => {
  let project: string;

  beforeAll(() => {
    project = fixtureRepository(['coverage', 'pytest', 'mypy']);
    commitBranch(project, 'non-ascii', {
      'src/demo/labels.py': `${LINE}\n${ASCII_LINE}\n`,
      ...MYPY_CONFIG,
    });
  });

  afterAll(removeRepositories);

  it('reports columns in UTF-16 code units, and none for mypy after non-ASCII text', async () => {
    const result = await gate(project, 'non-ascii', IN_CI);
    const columns = result
      .json('new-findings.json')
      .filter(({ tool, rule }) => RULES.has(`${tool}/${rule}`))
      .map(({ tool, location }) => ({ tool, ...location }))
      .sort((left, right) =>
        `${left.tool}${String(left.line)}`.localeCompare(`${right.tool}${String(right.line)}`),
      );

    expect(columns, result.text).toEqual([
      { tool: 'mypy', line: 1 },
      { tool: 'mypy', line: 2, column: ASCII_LINE.indexOf('missing_name') + 1 },
      { tool: 'ruff', line: 1, column: LINE.indexOf('undefined_name') + 1 },
      { tool: 'ruff', line: 2, column: ASCII_LINE.indexOf('missing_name') + 1 },
    ]);
  });
});
