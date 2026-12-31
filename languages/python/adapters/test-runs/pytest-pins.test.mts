import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  pinAddopts,
  pinnedEnvironmentAddopts,
  pinnedPytestArguments,
  readPytestAddopts,
  shellWords,
} from './pytest-pins.mts';
import { useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';

const { temporaryRoot } = useGitFixtures();

function project(files: Readonly<Record<string, string>>): string {
  const root = temporaryRoot('nitpicker-pytest-pins-');
  for (const [file, text] of Object.entries(files)) writeFileSync(path.join(root, file), text);
  return root;
}

describe('pinning the pytest options that let a failing run pass', () => {
  it('by default takes out stopping flags, test filters, reruns and disabled result plugins', () => {
    expect(
      pinAddopts(
        [
          '-ra',
          '-vx',
          '--maxfail=2',
          '-k',
          'not slow',
          '--deselect',
          'tests/test_a.py::test_b',
          '--reruns',
          '3',
          '-p',
          'no:junitxml',
          '-p',
          'no:cacheprovider',
          '--strict-markers',
          '--sw',
          '-kfast',
        ],
        { keepSelection: false },
      ),
    ).toEqual({
      kept: ['-ra', '-v', '-p', 'no:cacheprovider', '--strict-markers'],
      removed: [
        '-vx',
        '--maxfail=2',
        '-k not slow',
        '--deselect tests/test_a.py::test_b',
        '--reruns 3',
        '-p no:junitxml',
        '--sw',
        '-kfast',
      ],
    });
  });
  it('drops the flaky plugin options that rerun every failing test', () => {
    expect(
      pinAddopts(['-q', '--force-flaky', '--max-runs', '3', '--min-passes=1'], {
        keepSelection: false,
      }),
    ).toEqual({
      kept: ['-q'],
      removed: ['--force-flaky', '--max-runs 3', '--min-passes=1'],
    });
  });
  it('takes out the -m marker filter unless the selection is kept', () => {
    expect(
      pinAddopts(['-q', '-m', 'not slow', '-mfast', '--strict-markers'], { keepSelection: false }),
    ).toEqual({
      kept: ['-q', '--strict-markers'],
      removed: ['-m not slow', '-mfast'],
    });
  });
  it('keeps an -x that is the value of another short flag', () => {
    expect(pinAddopts(['-vWx'], { keepSelection: false }).kept).toEqual(['-vWx']);
  });
  it('splits addopts like a shell', () => {
    expect(shellWords(`-k "a and b" -o 'x=1 2' a\\ b`)).toEqual([
      '-k',
      'a and b',
      '-o',
      'x=1 2',
      'a b',
    ]);
  });
  it('reads addopts from the first pytest configuration file, in pytest order', () => {
    const root = project({
      'pytest.ini': '[pytest]\naddopts = -x -q\n',
      'pyproject.toml': '[tool.pytest.ini_options]\naddopts = ["--maxfail=1"]\n',
    });

    expect(readPytestAddopts(root)).toEqual({ file: 'pytest.ini', words: ['-x', '-q'] });
    expect(
      readPytestAddopts(
        project({ 'pyproject.toml': '[tool.pytest.ini_options]\naddopts = ["--maxfail=1"]\n' }),
      ),
    ).toEqual({ file: 'pyproject.toml', words: ['--maxfail=1'] });
    expect(
      readPytestAddopts(project({ 'setup.cfg': '[tool:pytest]\naddopts = -k smoke\n' })).words,
    ).toEqual(['-k', 'smoke']);
  });
  it('overrides addopts only when something is pinned, and turns reruns off when the plugin is installed', () => {
    expect(pinnedPytestArguments(project({ 'pytest.ini': '[pytest]\naddopts = -q -x\n' }))).toEqual(
      ['-o', 'addopts=-q'],
    );
    expect(pinnedPytestArguments(project({ 'pytest.ini': '[pytest]\naddopts = -q\n' }))).toEqual(
      [],
    );
    expect(pinnedPytestArguments(project({}), { rerunfailures: true })).toEqual(['-o', 'reruns=0']);
  });
  it('keeps the test selection the project configures and still drops the rest', () => {
    const addopts = `-x -m 'not stress' -k "not smoke" --deselect=tests/a.py::test_b -mfast`;
    const root = project({ 'pytest.ini': `[pytest]\naddopts = ${addopts}\n` });

    expect(pinnedPytestArguments(root)).toEqual([
      '-o',
      "addopts=-m 'not stress' -k 'not smoke' --deselect=tests/a.py::test_b -mfast",
    ]);
  });
  it('leaves a configuration that only selects tests as it is', () => {
    const root = project({ 'pytest.ini': "[pytest]\naddopts = -m 'not stress'\n" });

    expect(pinnedPytestArguments(root)).toEqual([]);
  });
  it('drops stopping flags and test selection from PYTEST_ADDOPTS', () => {
    expect(pinnedEnvironmentAddopts('-x --tb=short -k "a b"')).toEqual({
      PYTEST_ADDOPTS: '--tb=short',
    });
    expect(pinnedEnvironmentAddopts('--tb=short')).toEqual({});
    expect(pinnedEnvironmentAddopts(undefined)).toEqual({});
  });
  it('drops a selection written with its value attached from PYTEST_ADDOPTS', () => {
    expect(pinnedEnvironmentAddopts('-mslow --deselect=tests/test_a.py --tb=short')).toEqual({
      PYTEST_ADDOPTS: '--tb=short',
    });
  });
  it('leaves an option that is missing its value for pytest to report', () => {
    expect(pinnedEnvironmentAddopts('--tb=short -m')).toEqual({});
  });
  it.each(['pytest.ini', '.pytest.ini'])(
    'stops at %s even when it has no [pytest] section',
    (file) => {
      const root = project({ [file]: '[other]\n', 'tox.ini': '[pytest]\naddopts = -x\n' });

      expect(readPytestAddopts(root)).toEqual({ file, words: [] });
    },
  );
  it('passes over a tox.ini and a setup.cfg that hold no pytest section', () => {
    const root = project({ 'tox.ini': '[tox]\n', 'setup.cfg': '[metadata]\n' });

    expect(readPytestAddopts(root)).toEqual({ file: undefined, words: [] });
  });
  it('keeps a trailing backslash of addopts as a character', () => {
    expect(shellWords('a\\')).toEqual(['a\\']);
  });
  it('drops a run of -x flags whole', () => {
    expect(pinAddopts(['-xx', '-q'], { keepSelection: false })).toEqual({
      kept: ['-q'],
      removed: ['-xx'],
    });
  });
  it('quotes a kept word the shell would split', () => {
    expect(pinnedEnvironmentAddopts('-x --junit-prefix "it\'s here"')).toEqual({
      PYTEST_ADDOPTS: `--junit-prefix 'it'"'"'s here'`,
    });
  });
});
