import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule as noInternalMocks } from './no-internal-module-mocks.mts';
import { rule as noMockedSubject } from './no-mocking-subject-under-test.mts';
import { rule as noWaitFor } from './no-wait-for-with-fake-timers.mts';
import { rule as noPartialOutput } from './no-partial-output-assertion.mts';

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

tester.run('no-partial-output-assertion membership in a list', noPartialOutput, {
  valid: [
    "expect(['a', 'b']).toContain('a');",
    "expect(rules.map((rule) => rule.id)).toContain('some-id');",
    "const ids = Object.keys(table); expect(ids).toContain('some-id');",
    "function check(ids: readonly string[]) { expect(ids).toContain('some-id'); }",
    "let ids: Array<string> = read(); expect(ids).toContain('some-id');",
    "expect(Array.from(seen)).to.include('some-id');",
    "assert.include([first, second], 'some-id');",
    "const ids = items.filter(Boolean); assert.ok(ids.includes('some-id'));",
    "function check(...ids) { expect(ids).toContain('some-id'); }",
    "function check(ids?: Readonly<string[]> | null) { expect(ids).toContain('some-id'); }",
    "expect(rules?.map(String)).toContain('some-id');",
    "let ids = items.map(String); ids = read(); expect(ids).toContain('some-id');",
  ].map((code) => ({ filename, code })),
  invalid: [
    "expect(output).toContain('some-id');",
    "expect(text.split('\\n')).toContain('some-id');",
    "const ids: string = read(); expect(ids).toContain('some-id');",
    "let ids; ids = read(); expect(ids).toContain('some-id');",
    "expect(render()).to.include('some-id');",
    "expect(output.split('\\n').filter(Boolean)).toContain('some-id');",
    "const parts = output.split(','); expect(parts.map(trim).sort()).toContain('some-id');",
    "expect(constructor.from(seen)).toContain('some-id');",
    "function check(ids: string | string[]) { expect(ids).toContain('some-id'); }",
    "assert.ok(output.includes('some-id'));",
  ].map((code) => ({ filename, code, errors: [{ messageId: 'partialOutput' }] })),
});
