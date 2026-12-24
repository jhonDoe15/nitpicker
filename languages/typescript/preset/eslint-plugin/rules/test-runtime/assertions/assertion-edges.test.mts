import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule as noInternalMocks } from './no-internal-module-mocks.mts';
import { rule as noMockedSubject } from './no-mocking-subject-under-test.mts';
import { rule as noWaitFor } from './no-wait-for-with-fake-timers.mts';

const tester = typescriptRuleTester();
const filename = '/repo/tests/unit/service.test.ts';
const lines = (...parts: string[]) => parts.join('\n');

tester.run('no-internal-module-mocks unnamed targets', noInternalMocks, {
  valid: [
    {
      filename,
      code: lines("import * as service from '../../src/service';", "vi.spyOn(create(), 'run');"),
    },
  ],
  invalid: [],
});

tester.run('no-mocking-subject-under-test computed specifiers', noMockedSubject, {
  valid: [{ filename, code: lines("import { run } from '../../src/service';", 'vi.mock(name);') }],
  invalid: [],
});

const waitFor = "import { waitFor } from '@testing-library/react';";
const real = "it('real', async () => { await waitFor(check); });";

tester.run('no-wait-for-with-fake-timers hooks reached through members', noWaitFor, {
  valid: [lines(waitFor, 'globalThis.afterEach(() => jest.useFakeTimers());', real)],
  invalid: [
    {
      code: lines(waitFor, 'hooks[phase](() => jest.useFakeTimers());', real),
      errors: [{ messageId: 'fakeWait' }],
    },
  ],
});
