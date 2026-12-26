import { describe, expect, it } from 'vitest';
import { exceptionSentence } from '../exception-sentence.mts';
import { adviceProblems, withGrowthAdvice, withWorseMessage } from './finding-advice.mts';

const finding = {
  tool: 't',
  rule: 'r',
  path: 'a.ts',
  identity: 'i',
  classification: 'enforceable',
  message: 'Too long.',
};

describe('advice for a finding that has no ratchet texts', () => {
  it('keeps it as it is when it got worse', () => {
    expect(withWorseMessage(finding, 3)).toBe(finding);
  });

  it('refuses to add growth advice that is missing', () => {
    expect(() => withGrowthAdvice(finding, 3)).toThrow(new TypeError('growthAdvice is missing'));
  });
});

const entry = { rule: 'r', paths: ['a.ts'], reason: 'why' };
const routed = `Too long. ${exceptionSentence(JSON.stringify(entry))}`;
const LIST = 'exceptions';

describe('problems with the advice a finding carries', () => {
  it('has none for an exception entry the message prints, or for no advice at all', () => {
    expect(adviceProblems({ message: routed, exception: entry, exceptionList: LIST })).toEqual([]);
    expect(adviceProblems({ message: routed })).toEqual([]);
  });

  it('names an allowed form the message lacks and a list without an entry', () => {
    const problems = adviceProblems({
      message: 'Too long.',
      allowedForm: 'Split it.',
      exceptionList: LIST,
    });

    expect(problems).toEqual([
      'allowedForm is not part of the message: Split it.',
      'exceptionList needs exception, the entry to add',
    ]);
  });

  it('names a malformed entry with no list and no printed sentence', () => {
    expect(adviceProblems({ message: 'Too long.', exception: {} })).toEqual([
      'exception must have a rule, a non-empty paths array and a reason',
      'exception needs exceptionList: "exceptions" or "python.exceptions"',
      'exception is set, but the message prints no exception sentence',
    ]);
  });

  it('names an entry that differs from the printed one', () => {
    const other = { ...entry, reason: 'else' };

    expect(adviceProblems({ message: routed, exception: other, exceptionList: LIST })).toEqual([
      `exception ${JSON.stringify(other)} in "exceptions" differs from the entry the message prints`,
    ]);
  });
});
