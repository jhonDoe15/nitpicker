import { describe, expect, it } from 'vitest';
import { readSlowTestFindings, slowCandidates } from '../slow-tests.mts';
import { useGitFixtures } from '../../../../../core/diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../../../../core/diff/git/test-support/fixture-files.mts';

const { temporaryRoot } = useGitFixtures();

function directory(files: Readonly<Record<string, string>> = {}): string {
  const root = temporaryRoot('nitpicker-slow-edges-');
  writeFiles(root, files);
  return root;
}

function report(...cases: readonly string[]): string {
  return directory({ 'pytest-junit.xml': `<testsuite>${cases.join('')}</testsuite>` });
}

function summaries(options: Parameters<typeof readSlowTestFindings>[0]) {
  return readSlowTestFindings(options).map(({ path: file, location, message }) => [
    file,
    location,
    message.split(';')[0],
  ]);
}

describe('slow tests whose report and source disagree', () => {
  it('reports a test whose file is gone as new, without a line', () => {
    const reportRoot = report(
      '<testcase classname="tests.test_gone.TestA" name="test_x" file="tests/test_gone.py" time="7"/>',
      '<testcase classname="tests.test_lost" name="test_y" file="tests/test_lost.py" time="8"/>',
    );

    expect(summaries({ reportRoot, projectRoot: directory(), baselineRoot: directory() })).toEqual([
      ['tests/test_gone.py', undefined, 'TestA.test_x took 7.0 s'],
      ['tests/test_lost.py', undefined, 'test_y took 8.0 s'],
    ]);
  });
  it('reads no source for a case that names no file', () => {
    const reportRoot = report('<testcase classname="tests.test_a" name="test_x" time="7"/>');

    const { runs, notices } = slowCandidates({ reportRoot, projectRoot: directory() });

    expect([runs.map(({ block }) => block), notices]).toEqual([[undefined], []]);
  });
  it('finds the test by its name and class when the reported line is elsewhere', () => {
    const projectRoot = directory({
      'tests/test_a.py': 'class TestA:\n    def test_x(self):\n        pass\n',
    });
    const reportRoot = report(
      '<testcase classname="tests.test_a.TestA" name="test_x" file="tests/test_a.py" line="40" time="7"/>',
    );

    expect(summaries({ reportRoot, projectRoot })).toEqual([
      ['tests/test_a.py', { line: 2 }, 'TestA.test_x took 7.0 s'],
    ]);
  });
  it('keeps the slowest parametrized run when a faster one follows it', () => {
    const reportRoot = report(
      '<testcase classname="tests.test_a" name="test_x[1]" file="tests/test_a.py" time="9"/>',
      '<testcase classname="tests.test_a" name="test_x[2]" file="tests/test_a.py" time="8"/>',
    );

    expect(summaries({ reportRoot, projectRoot: directory() })).toEqual([
      ['tests/test_a.py', undefined, 'test_x took 9.0 s'],
    ]);
  });
});
