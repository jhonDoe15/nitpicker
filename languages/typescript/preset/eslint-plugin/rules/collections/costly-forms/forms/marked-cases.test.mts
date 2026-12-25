import { describe, expect, it } from 'vitest';
import { reported } from './test-support/marked-cases.mts';

describe('marked cases', () => {
  it('places each mark', () => {
    expect(reported('two', 'a;\n  «b; «c', { messageId: 'x' }, { messageId: 'y' }).errors).toEqual([
      { messageId: 'x', line: 2, column: 3 },
      { messageId: 'y', line: 2, column: 6 },
    ]);
  });

  it('refuses a case whose marks and errors differ in number', () => {
    expect(() => reported('none', 'a', { messageId: 'x' })).toThrow('none: 0 marks for 1 errors');
  });
});
