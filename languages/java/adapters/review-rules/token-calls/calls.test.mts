import { describe, expect, it } from 'vitest';
import { parseSource } from '../max-value-sums/source/source-file.mts';
import { endOfCondition, lastName, methodCalls, startOfStatement, textOf } from './calls.mts';

function parsed(text: string) {
  return parseSource(text, { file: 'A.java', kotlin: false });
}

function at(text: string, word: string): number {
  return parsed(text).tokens.findIndex((token) => token.text === word);
}

function whole(text: string) {
  return { from: 0, to: parsed(text).tokens.length };
}

describe('the last name of an expression', () => {
  it.each([
    ['a call', 'host.name()', 'name'],
    ['empty parentheses', '()', undefined],
    ['an indexed element', 'names[0]', undefined],
    ['a lone opening parenthesis', 'x(', 'x'],
  ])('of %s', (_, text, name) => {
    expect(lastName(parsed(text), whole(text))).toBe(name);
  });
});

describe('receivers and statements', () => {
  it('reads a call whose receiver is missing at the start of the text', () => {
    const source = parsed('.trim()');
    expect(methodCalls(source).map(({ receiver }) => receiver && textOf(source, receiver))).toEqual(
      [''],
    );
  });

  it('starts a statement after the previous one and ends a condition at its block', () => {
    const text = 'void f() { first(); second(x) { } }';
    const source = parsed(text);
    expect(startOfStatement(source, at(text, 'second'))).toBe(at(text, 'second'));
    expect(startOfStatement(source, at(text, 'first'))).toBe(at(text, 'first'));
    expect(endOfCondition(source, at(text, 'second'))).toBe(at(text, 'second') + 4);
  });

  it('runs to the end of the text when nothing ends the condition', () => {
    expect(endOfCondition(parsed('a && b'), 0)).toBe(3);
  });
});
