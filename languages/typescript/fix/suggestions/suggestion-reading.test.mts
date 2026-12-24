import { describe, expect, it } from 'vitest';
import { messageOf } from '../typed/eslint-report.mts';
import { singleSuggestionEdit, textEditOf } from './apply-suggestions.mts';
import { isRuleSelected } from './typed/suggestion-views.mts';

describe('singleSuggestionEdit on a message ESLint left incomplete', () => {
  it('takes the single suggestion of a message with no rule', () => {
    const message = { line: 3, suggestions: [{ fix: { range: [0, 1], text: 'b' } }] };

    expect(singleSuggestionEdit(message, 'a;')).toEqual({
      start: 0,
      end: 1,
      text: 'b',
      rule: undefined,
      line: 3,
    });
  });

  it('gives nothing for a suggestion with no fix', () => {
    expect(singleSuggestionEdit({ ruleId: 'use-isnan', suggestions: [{}] }, 'a;')).toBeUndefined();
  });
});

describe('textEditOf', () => {
  it.each([
    ['a backwards range', { range: [2, 1], text: 'a' }],
    ['a fractional position', { range: [0.5, 1], text: 'a' }],
    ['no text', { range: [0, 1] }],
  ])('rejects %s', (_name, fix) => {
    expect(textEditOf(fix)).toBeUndefined();
  });
});

describe('messageOf', () => {
  it('marks a position that is not a number and drops text that is not a string', () => {
    expect(messageOf({ fix: { range: ['0', 2], text: 3 } })).toEqual({
      fix: { range: [Number.NaN, 2] },
    });
  });
});

describe('isRuleSelected', () => {
  it('selects no message without a rule', () => {
    expect(isRuleSelected(undefined, [])).toBe(false);
  });
});
