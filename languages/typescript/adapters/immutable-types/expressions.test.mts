import { describe, expect, it } from 'vitest';
import { typescriptApi } from '../typed/typescript-program.mts';
import { initializerOf } from '../../typescript-api/test-support/initializer-of.mts';
import { kindOfExpression } from './expressions.mts';

const ts = typescriptApi();

function kindOf(code: string) {
  const initializer = initializerOf(ts, code);
  return initializer === undefined ? undefined : kindOfExpression(initializer);
}

describe('kindOfExpression for calls', () => {
  it.each([
    ['Map.groupBy(items, key)', 'map'],
    ['Object.groupBy(items, key)', 'groupBy'],
    ['/a/.exec(text)', 'execArray'],
    ['Array.from(items)', 'array'],
    ['items.filter(keep)', 'array'],
    ['z.object({})', 'schema'],
    ['z.string().min(1)', 'schema'],
  ])('classifies %s', (code, expected) => {
    expect(kindOf(code)).toBe(expected);
  });

  it('looks through the wrappers around a value', () => {
    expect(kindOf('(([] as string[]) satisfies unknown)!')).toBe('array');
  });

  it('looks through ten thousand wrappers without overflowing the stack', () => {
    const wrapped = Array.from({ length: 10_000 }).reduce<Parameters<typeof kindOfExpression>[0]>(
      (inner) => ts.factory.createParenthesizedExpression(inner),
      ts.factory.createArrayLiteralExpression(),
    );

    expect(kindOfExpression(wrapped)).toBe('array');
  });

  it.each([
    'value',
    'render()',
    'service.load()',
    'this.service.load()',
    'service.load().result()',
  ])('leaves %s unclassified', (code) => {
    expect(kindOf(code)).toBeUndefined();
  });
});
