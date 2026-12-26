import { describe, expect, it } from 'vitest';
import {
  DEFAULT_NORECURSEDIRS,
  DEFAULT_PYTHON_FILES,
  readPytestConfig,
  shellWords,
} from './pytest-config.mts';
import { useGitFixtures } from '../../../../../core/diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../../../../core/diff/git/test-support/fixture-files.mts';

const { temporaryRoot } = useGitFixtures();

function project(files: Readonly<Record<string, string>>): string {
  const root = temporaryRoot('nitpicker-pytest-config-');
  writeFiles(root, files);
  return root;
}

describe('the files pytest collects', () => {
  it('default to test_*.py and *_test.py', () => {
    expect(readPytestConfig(project({})).pythonFiles).toEqual(['test_*.py', '*_test.py']);
    expect(DEFAULT_PYTHON_FILES).toEqual(['test_*.py', '*_test.py']);
  });

  it('come from pytest.ini', () => {
    const root = project({ 'pytest.ini': '[pytest]\npython_files = check_*.py *_check.py\n' });

    expect(readPytestConfig(root).pythonFiles).toEqual(['check_*.py', '*_check.py']);
  });

  it('come from a list continued over several lines', () => {
    const root = project({
      'pytest.ini': '[pytest]\npython_files =\n    check_*.py\n    tests.py\naddopts = -q\n',
    });

    expect(readPytestConfig(root).pythonFiles).toEqual(['check_*.py', 'tests.py']);
  });

  it('come from pyproject.toml, as a string or a list, in either table', () => {
    const asString = project({
      'pyproject.toml': '[tool.pytest.ini_options]\npython_files = "check_*.py tests.py"\n',
    });
    const asList = project({
      'pyproject.toml': '[tool.pytest.ini_options]\npython_files = ["check_*.py", "tests.py"]\n',
    });
    const native = project({
      'pyproject.toml': '[tool.pytest]\npython_files = ["native_*.py"]\n',
    });

    expect(readPytestConfig(asString).pythonFiles).toEqual(['check_*.py', 'tests.py']);
    expect(readPytestConfig(asList).pythonFiles).toEqual(['check_*.py', 'tests.py']);
    expect(readPytestConfig(native).pythonFiles).toEqual(['native_*.py']);
  });

  it('come from pytest.toml and .pytest.toml', () => {
    const visible = project({ 'pytest.toml': '[pytest]\npython_files = ["own_*.py"]\n' });
    const hidden = project({ '.pytest.toml': '[pytest]\npython_files = ["hidden_*.py"]\n' });

    expect(readPytestConfig(visible).pythonFiles).toEqual(['own_*.py']);
    expect(readPytestConfig(hidden).pythonFiles).toEqual(['hidden_*.py']);
  });

  it('come from tox.ini and setup.cfg', () => {
    const tox = project({ 'tox.ini': '[pytest]\npython_files = tox_*.py\n' });
    const setup = project({ 'setup.cfg': '[tool:pytest]\npython_files = setup_*.py\n' });

    expect(readPytestConfig(tox).pythonFiles).toEqual(['tox_*.py']);
    expect(readPytestConfig(setup).pythonFiles).toEqual(['setup_*.py']);
  });

  it('prefer pytest.toml, pytest.ini, then pyproject.toml, over the other files', () => {
    const files = {
      'pytest.ini': '[pytest]\npython_files = ini_*.py\n',
      'pyproject.toml': '[tool.pytest.ini_options]\npython_files = "toml_*.py"\n',
      'tox.ini': '[pytest]\npython_files = tox_*.py\n',
    };

    expect(readPytestConfig(project(files)).pythonFiles).toEqual(['ini_*.py']);
    expect(readPytestConfig(project({ ...files, 'pytest.ini': '[pytest]\n' })).pythonFiles).toEqual(
      DEFAULT_PYTHON_FILES,
    );
    expect(
      readPytestConfig(
        project({ ...files, 'pytest.toml': '[pytest]\npython_files = ["own_*.py"]\n' }),
      ).pythonFiles,
    ).toEqual(['own_*.py']);
    expect(
      readPytestConfig(project({ 'pyproject.toml': files['pyproject.toml'] })).pythonFiles,
    ).toEqual(['toml_*.py']);
  });

  it.each([
    [
      'a pyproject.toml without a pytest section',
      { 'pyproject.toml': '[tool.black]\nline-length = 88\n' },
    ],
    ['an invalid pyproject.toml', { 'pyproject.toml': '[tool.pytest\n' }],
    ['an empty python_files', { 'pytest.ini': '[pytest]\npython_files =\n' }],
    ['another section', { 'tox.ini': '[testenv]\npython_files = x.py\n' }],
  ])('stay the default with %s', (_name, files) => {
    expect(readPytestConfig(project(files)).pythonFiles).toEqual(DEFAULT_PYTHON_FILES);
  });
});

describe('the rest of the collection settings', () => {
  it('default to the pytest defaults', () => {
    expect(readPytestConfig(project({}))).toEqual({
      pythonFiles: DEFAULT_PYTHON_FILES,
      pythonClasses: ['Test'],
      pythonFunctions: ['test'],
      norecursedirs: DEFAULT_NORECURSEDIRS,
      testpaths: [],
      xfailStrict: false,
      addopts: [],
    });
  });

  it('read classes, functions, directories, test paths and options from pytest.ini', () => {
    const root = project({
      'pytest.ini': [
        '[pytest]',
        'python_classes = Check *Suite',
        'python_functions = check_*',
        'norecursedirs = slow legacy',
        'testpaths = tests unit',
        'addopts = -q --deselect "tests/a.py::test one" -k "not slow"',
      ].join('\n'),
    });

    expect(readPytestConfig(root)).toEqual({
      pythonFiles: DEFAULT_PYTHON_FILES,
      pythonClasses: ['Check', '*Suite'],
      pythonFunctions: ['check_*'],
      norecursedirs: ['slow', 'legacy'],
      testpaths: ['tests', 'unit'],
      xfailStrict: false,
      addopts: ['-q', '--deselect', 'tests/a.py::test one', '-k', 'not slow'],
    });
  });

  it('read a list of options from pyproject.toml', () => {
    const root = project({
      'pyproject.toml': '[tool.pytest]\naddopts = ["-q", "--ignore=tests/old"]\n',
    });

    expect(readPytestConfig(root).addopts).toEqual(['-q', '--ignore=tests/old']);
  });

  it.each([
    ['pytest.ini', '[pytest]\nxfail_strict = true\n'],
    ['pytest.ini', '[pytest]\nxfail_strict = 1\n'],
    ['pyproject.toml', '[tool.pytest.ini_options]\nxfail_strict = true\n'],
    ['setup.cfg', '[tool:pytest]\nxfail_strict = True\n'],
    ['pytest.ini', '[pytest]\nxfail_strict = true ; always\n'],
    ['pytest.ini', '[pytest]\nxfail_strict = true # always\n'],
    ['pytest.ini', '[pytest]\naddopts = -o xfail_strict=true\n'],
    ['pytest.ini', '[pytest]\naddopts = -q -o xfail_strict=True\n'],
    ['pytest.ini', '[pytest]\naddopts = -oxfail_strict=1\n'],
    ['pytest.ini', '[pytest]\naddopts = --override-ini xfail_strict=true\n'],
    ['pytest.ini', '[pytest]\naddopts = --override-ini=xfail_strict=true\n'],
    ['pytest.ini', '[pytest]\nxfail_strict = false\naddopts = -o xfail_strict=true\n'],
    ['pyproject.toml', '[tool.pytest.ini_options]\naddopts = "-o xfail_strict=true"\n'],
  ])('read xfail_strict from %s', (file, text) => {
    expect(readPytestConfig(project({ [file]: text })).xfailStrict).toBe(true);
  });

  it.each([
    ['pytest.ini', '[pytest]\nxfail_strict = false\n'],
    ['pytest.ini', '[pytest]\nxfail_strict = false ; not yet\n'],
    ['pytest.ini', '[pytest]\naddopts = -q\n'],
    ['pytest.ini', '[pytest]\nxfail_strict = true\naddopts = -o xfail_strict=false\n'],
    ['pytest.ini', '[pytest]\naddopts = -o other=true\n'],
  ])('leave xfail_strict off for %s', (file, text) => {
    expect(readPytestConfig(project({ [file]: text })).xfailStrict).toBe(false);
  });

  it('split options like a shell', () => {
    expect(shellWords(`-k 'a b' --x="c d" ""`)).toEqual(['-k', 'a b', '--x=c d', '']);
  });
});

describe('the config file that wins', () => {
  it.each([
    ['a pytest.toml that does not parse', { 'pytest.toml': '[pytest\n' }],
    ['a pytest.toml whose pytest key is no table', { 'pytest.toml': 'pytest = 5\n' }],
    ['a pytest.ini without a [pytest] section', { 'pytest.ini': '[other]\n' }],
  ])('is %s, which ends the search with the defaults', (_, own) => {
    const root = project({ 'setup.cfg': '[tool:pytest]\npython_files = later_*.py\n', ...own });

    expect(readPytestConfig(root).pythonFiles).toEqual(DEFAULT_PYTHON_FILES);
  });

  it('reads the root table of a pytest.toml without a [pytest] table', () => {
    const root = project({ 'pytest.toml': 'python_files = ["root_*.py"]\n' });

    expect(readPytestConfig(root).pythonFiles).toEqual(['root_*.py']);
  });
});
