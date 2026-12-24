import { afterEach, describe, expect, it } from 'vitest';
import { TestRunError, test as runTests } from '../../execution/test-step.mts';
import { createFakeProjects } from '../../test-support/fake-project.mts';
import { spawnFakeToolsAsText } from '../../test-support/fake-toolchain.mts';

const fakes = createFakeProjects();

afterEach(fakes.cleanup);

describe('the outcome of a test step that fails', () => {
  it('keeps a cause that is not an Error as its message', () => {
    const failed = new TestRunError('no space left', { testsRan: false });

    expect([failed.message, failed.cause, failed.outcome, failed.rule]).toEqual([
      'no space left',
      'no space left',
      { testsRan: false },
      undefined,
    ]);
  });
  it('lists the failing pytest tests from the JUnit report', () => {
    const root = fakes.project({
      'test-exit.txt': '1\n',
      'junit.xml':
        '<testsuite><testcase classname="tests.test_a" name="test_x" file="tests/test_a.py" line="0" time="0"><failure message="boom"/></testcase></testsuite>',
    });
    const { context } = fakes.contextFor(
      root,
      { testRunner: 'pytest' },
      { spawn: spawnFakeToolsAsText },
    );

    expect(runTests(context)).toEqual({
      testsRan: true,
      testFailures: [
        {
          id: 'tests/test_a.py::test_x',
          file: 'tests/test_a.py',
          notRun: false,
          failure: { message: 'boom' },
        },
      ],
    });
  });
});
