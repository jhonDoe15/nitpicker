import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { VIOLATION } from '../test-support/python-preset-data.mts';
import { commitBranch, gate, useRepositories } from '../test-support/python-e2e-support.mts';
import { loadLanguages } from '../../../../../core/languages/language-table.mts';

await loadLanguages(['python']);

const { fixtureRepository, removeRepositories } = useRepositories();

const pythonE2eEnabled = process.env['NITPICKER_PYTHON_E2E'] === '1';

const BRANCHY = `def score(n: int) -> int:
    total = 0
${'    if n > 0:\n        total += 1\n'.repeat(15)}    return total
`;

const QUICK_LINE =
  'Quick run: skipped mutation, tests, coverage, crap, test-runtime. Run nitpicker without --quick before you finish.';

describe.skipIf(!pythonE2eEnabled)('Python preset quick run end to end', () => {
  let project: string;
  beforeAll(() => {
    project = fixtureRepository(['coverage', 'mutmut', 'pytest', 'mypy']);
    commitBranch(project, 'failing-test', {
      'tests/test_more.py': 'def test_one():\n    assert 1 == 2\n',
      'src/demo/bad.py': VIOLATION,
      'src/demo/branchy.py': BRANCHY,
    });
  });
  afterAll(removeRepositories);
  it('judges the static findings, skips the tests and the mutation run, and says so', async () => {
    const result = await gate(project, 'failing-test', { extra: ['--quick'] });

    expect(result.exitCode, result.text).toBe(1);
    expect(result.json('tool-errors.json')).toEqual([]);
    expect(
      result
        .json('new-findings.json')
        .filter(({ tool, path: file }) => tool.startsWith('ruff') && file === 'src/demo/bad.py')
        .map(({ tool, rule }) => `${tool} ${rule}`)
        .sort(),
    ).toEqual(['ruff F401', 'ruff-format format']);
    const summary = result.json('summary.json');
    expect(summary.tools.map(({ name }) => name)).toEqual(['python', 'repository-hygiene']);
    expect(summary.quick.message).toBe(QUICK_LINE);
    expect(result.text).toContain(QUICK_LINE);
  });
  it('fails a async function of cyclomatic complexity 16 with structure function-complexity-limit', async () => {
    const result = await gate(project, 'failing-test', { extra: ['--quick'] });

    expect(
      result
        .json('new-findings.json')
        .filter(({ rule }) => rule === 'function-complexity-limit')
        .map(({ tool, rule, path: file }) => `${tool} ${rule} ${file}`),
    ).toEqual(['structure function-complexity-limit src/demo/branchy.py']);
  });
  it('still reports the failing test in the full run of the same branch', async () => {
    const result = await gate(project, 'failing-test');

    expect(result.exitCode, result.text).toBe(1);
    expect(result.json('tool-errors.json').map(({ rule }) => rule)).toEqual(['tests-failed']);
    expect(result.json('summary.json').quick).toBeUndefined();
  });
});
