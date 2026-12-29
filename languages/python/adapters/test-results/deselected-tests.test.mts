import { mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { writeFiles } from '../../../../core/diff/git/test-support/fixture-files.mts';
import { test as runTests } from '../execution/test-step.mts';
import { createToolContext } from '../python-tools.mts';
import { deselectedReportEnvironment, withDeselectedTests } from './deselected-tests.mts';

const roots: string[] = [];

function directory(): string {
  const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-deselected-')));
  roots.push(root);
  return root;
}

afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

function merged(
  records: readonly { readonly file: string; readonly test: string }[],
  reported: readonly Record<string, unknown>[] = [],
): unknown {
  const projectRoot = directory();
  const reportRoot = directory();
  const lines = records.map(({ file, test }) =>
    JSON.stringify({ file: path.resolve(projectRoot, file), line: 3, test }),
  );
  const { NITPICKER_DESELECTED_REPORT: report = '' } = deselectedReportEnvironment({ reportRoot });
  writeFileSync(report, `${lines.join('\n')}\n`);
  return JSON.parse(withDeselectedTests(JSON.stringify(reported), { reportRoot, projectRoot }));
}

function added(file: string, subject: string) {
  return { rule: 'uncollected-tests', path: file, subject, line: 3 };
}

describe('tests pytest deselected', () => {
  it('reports each one once, however many of its cases were deselected', () => {
    const record = { file: 'tests/test_a.py', test: 'test_b' };
    expect(merged([record, record])).toEqual([added('tests/test_a.py', 'test_b (deselected)')]);
  });

  it('leaves a test the rules already report, and one outside the project', () => {
    const known = added('tests/test_a.py', 'TestA.test_b (-m)');
    expect(
      merged(
        [
          { file: 'tests/test_a.py', test: 'TestA.test_b' },
          { file: '../elsewhere/test_c.py', test: 'test_c' },
        ],
        [known],
      ),
    ).toEqual([known]);
  });

  it('keeps each hidden case apart, and drops the cases of a test the rules report', () => {
    const file = 'tests/test_a.py';
    const known = added(file, 'test_c (-k)');
    const records = ['test_b[1]', 'test_b[2]', 'test_c[1]'].map((test) => ({ file, test }));
    expect(merged(records, [known])).toEqual([
      known,
      added(file, 'test_b[1] (deselected)'),
      added(file, 'test_b[2] (deselected)'),
    ]);
  });

  it('adds nothing when no tests ran', () => {
    const reportRoot = directory();
    expect(withDeselectedTests('[]', { reportRoot, projectRoot: reportRoot })).toBe('[]');
  });

  it.runIf(process.env['NITPICKER_PYTHON_E2E'] === '1')(
    'records what a whole-file, directory-name and marker selection hides',
    () => {
      const projectRoot = directory();
      const reportRoot = directory();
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
      const found = JSON.parse(withDeselectedTests('[]', { reportRoot, projectRoot })) as {
        path: string;
        subject: string;
      }[];
      expect(found.map((entry) => `${entry.path} ${entry.subject}`).toSorted()).toEqual([
        'tests/integration/test_deep.py test_ok (deselected)',
        'tests/test_cases.py test_n[2] (deselected)',
        'tests/test_rest.py test_marked (deselected)',
        'tests/test_whole.py test_ok (deselected)',
      ]);
    },
    120_000,
  );
});
