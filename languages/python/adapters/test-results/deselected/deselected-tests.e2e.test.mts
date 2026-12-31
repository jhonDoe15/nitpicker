import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../../../core/diff/git/test-support/fixture-files.mts';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../../shared/values/readers.mts';
import { test as runTests } from '../../execution/test-step.mts';
import { createToolContext } from '../../python-tools.mts';
import { withDeselectedTests } from '../deselected-tests.mts';

const project = useTempProjects('nitpicker-deselected-');

describe.runIf(process.env['NITPICKER_PYTHON_E2E'] === '1')('pytest deselection', () => {
  it('records what a whole-file, directory-name and marker selection hides', () => {
    const projectRoot = project({});
    const reportRoot = project({});
    const passing = 'def test_ok():\n    assert True\n';
    writeFiles(projectRoot, {
      'pytest.ini':
        '[pytest]\naddopts = --deselect=tests/test_whole.py -k "not integration" -m "not slow"\n',
      'tests/test_whole.py': passing,
      'tests/integration/test_deep.py': passing,
      'tests/conftest.py': [
        'import pytest',
        'def pytest_collection_modifyitems(items):',
        '    for item in items:',
        '        if item.name == "test_marked":',
        '            item.add_marker(pytest.mark.slow)',
        '',
      ].join('\n'),
      'tests/test_rest.py': `def test_marked():\n    assert True\n\n\n${passing}`,
      'tests/test_cases.py': [
        'import pytest',
        '@pytest.mark.parametrize("n", [1, pytest.param(2, marks=pytest.mark.slow)])',
        'def test_n(n):',
        '    assert n',
        '',
      ].join('\n'),
    });
    runTests(
      createToolContext({
        projectRoot,
        liveRoot: projectRoot,
        settings: { environment: 'path', testRunner: 'pytest', sourceRoots: ['src'] },
        reportRoot,
      }),
    );
    const found = listOf(parseJson(withDeselectedTests('[]', { reportRoot, projectRoot })));
    const named = found.map(
      (entry) => `${textOf(fieldOf(entry, 'path'))} ${textOf(fieldOf(entry, 'subject'))}`,
    );
    expect(named.toSorted()).toEqual([
      'tests/integration/test_deep.py test_ok (deselected)',
      'tests/test_cases.py test_n[2] (deselected)',
      'tests/test_rest.py test_marked (deselected)',
      'tests/test_whole.py test_ok (deselected)',
    ]);
  }, 120_000);
});
