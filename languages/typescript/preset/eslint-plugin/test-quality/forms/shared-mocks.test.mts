import { rule } from '../shared-mocks/no-uncleared-shared-mock.mts';
import { typescriptRuleTester } from '../../test-support/rule-tester.mts';

const IMPORTS = "import { describe, expect, it, vi, beforeEach } from 'vitest';";
const SEND = 'const send = vi.fn();';
const COUNT = 'expect(send).toHaveBeenCalledTimes(1);';
const TESTS = `it('a', () => { ${COUNT} });\nit('b', () => { ${COUNT} });`;
const lines = (...parts: string[]) => [IMPORTS, ...parts].join('\n');

function shared(code: string, tests = '2', form = 'toHaveBeenCalledTimes') {
  return {
    code,
    errors: [
      { messageId: 'sharedMock', data: { name: 'send', tests, form, reset: 'send.mockClear()' } },
    ],
  };
}

typescriptRuleTester().run('no-uncleared-shared-mock declarations and clears', rule, {
  valid: [
    lines('const { send } = vi.hoisted(() => { return { send: vi.fn() }; });', TESTS),
    lines('const { send } = vi.hoisted(factory);', TESTS),
    lines('const { send } = vi.hoisted(() => value);', TESTS),
    lines('const { send } = other.hoisted(() => ({ send: vi.fn() }));', TESTS),
    lines("const { send } = vi.hoisted(() => ({ ...rest, 'send': vi.fn(), send: 1 }));", TESTS),
    lines('const { send } = source;', 'declare const { other }: Source;', TESTS),
    lines('let send;', TESTS),
    lines(SEND, TESTS, 'make().mockClear();'),
    lines(SEND, TESTS, '(send as Mock)!.mockClear();'),
    lines(SEND, TESTS, 'vi.mocked(send).mockReset();'),
    lines(
      SEND,
      "it('a', () => { expect(a.send).toHaveBeenCalledTimes(1); });",
      "it('b', () => { send(); });",
    ),
    lines(SEND, "it.each([1])('a %s', () => { expect(send).toHaveBeenCalledTimes(1); });"),
    lines(SEND, 'if (flag) beforeEach(() => { send(); });', "it('a', () => {});", COUNT),
    lines(SEND, `export default function () { ${COUNT} }`, "it('a', () => {});"),
    lines(SEND, "it('a', () => { a.b.mock.calls; send(); });", "it('b', () => { send(); });"),
    lines(SEND, "it('a', () => { assert(send).toHaveBeenCalledTimes(1); send[name](); });"),
    lines("import type { send } from './send';", "vi.mock('./send');", TESTS),
  ],
  invalid: [
    shared(lines('const { send } = vi.hoisted(() => ({ send: vi.fn() }));', TESTS)),
    shared(lines(SEND, TESTS, 'vi[name](send).mockName();')),
    shared(
      lines(SEND, "it.each(table)('a %s', () => { expect(send).toHaveBeenCalledTimes(1); });"),
    ),
    shared(lines(SEND, "it.each`a`('a', () => { expect(send).toHaveBeenCalledTimes(1); });")),
    shared(lines(SEND, 'beforeEach(() => { send(); });', TESTS)),
    shared(lines(SEND, `function sent() { ${COUNT} }`, "it('a', () => { sent(); });", TESTS), '3'),
    shared(lines(SEND, `const sent = () => { ${COUNT} };`, "it('a', sent);", TESTS), '3'),
  ],
});
