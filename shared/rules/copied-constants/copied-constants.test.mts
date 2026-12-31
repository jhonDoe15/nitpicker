import { describe, expect, it } from 'vitest';
import { copiedConstantMessage } from './copied-constants.mts';

describe('the message about a copied constant', () => {
  it('keeps a braced word of the pinned test that names no value', () => {
    const message = copiedConstantMessage({
      names: ['LIMIT'],
      owner: 'app/limits.py',
      literal: { kind: 'string', value: 'ten' },
      pin: 'see {nowhere}',
    });

    expect(message).toBe(
      'This literal copies LIMIT from app/limits.py: when LIMIT changes, the test keeps checking the old ' +
        'value or stops testing the case it was written for. Use LIMIT (or build the text from it). ' +
        'If the value is a contract the test pins on purpose, assert it next to the constant: see {nowhere}.',
    );
  });

  it('names every constant with the value', () => {
    const message = copiedConstantMessage({
      names: ['LIMIT', 'TOP', 'MAX'],
      owner: 'app/limits.py',
      literal: { kind: 'number', value: 40 },
      pin: 'x',
    });

    expect(message).toBe(
      'This literal copies LIMIT (and TOP, MAX, which hold the same value) from app/limits.py: when LIMIT ' +
        'changes, the test keeps checking the old value or stops testing the case it was written for. Use LIMIT ' +
        '(or an expression on it, such as LIMIT + 1). If the value is a contract the test pins on purpose, assert it next to the constant: x.',
    );
  });
});
