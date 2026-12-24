import { describe, expect, it } from 'vitest';
import { parseArguments } from '../scanning/scan.mts';
import { annotationBounds, combineBounds } from './bounds.mts';

describe('the bounds a validation annotation states', () => {
  it.each([
    ['Size', 'min = 2, max = 8', 'String', { min: 2, max: 8 }],
    ['Length', '3, 9', 'string', { min: 3, max: 9 }],
    ['Length', 'max = 9', 'string', { min: undefined, max: 9 }],
    ['MaxLength', '4', 'string', { min: undefined, max: 4 }],
    ['MinLength', '4', 'string', { min: 4, max: undefined }],
    ['Matches', '/^a{2}$/', 'string', { min: 2, max: 2 }],
    ['Matches', '/a/', 'string', {}],
    ['Pattern', 'regexp = "a{2,3}"', 'String', { min: 2, max: 3 }],
    ['Pattern', '"a"', 'String', { min: 1, max: 1 }],
    ['Max', '7', 'int', { maximum: 7 }],
    ['Max', 'value = 7', 'int', { maximum: 7 }],
    ['DecimalMax', '"2.5"', 'BigDecimal', { maximum: 2.5 }],
    ['DecimalMax', 'value = "3"', 'BigDecimal', { maximum: 3 }],
    ['Digits', 'integer = 3, fraction = 2', 'String', { max: 6 }],
    ['Digits', 'integer = 3', 'String', { max: 3 }],
    ['Digits', 'integer = 3, fraction = 0', 'int', { maximum: 999 }],
    ['Digits', 'fraction = 2', 'int', {}],
    ['Pattern', 'message = "digits"', 'String', {}],
    ['Email', '', 'String', {}],
    ['Size', 'max = LIMIT', 'String', { min: undefined, max: undefined, unresolved: true }],
  ])('reads @%s(%s) on a %s', (name, args, type, bounds) => {
    expect(annotationBounds(name, parseArguments(args), type)).toStrictEqual(bounds);
  });

  it('keeps the tightest of several finite limits', () => {
    const combined = combineBounds([
      { max: 9, min: 1, maximum: 50 },
      { max: 5, min: 3, maximum: 20 },
      { max: Number.POSITIVE_INFINITY, min: 0 },
    ]);

    expect(combined).toStrictEqual({ unresolved: false, max: 5, min: 3, maximum: 20 });
  });
});
