import { describe, expect, it } from 'vitest';
import { isLiteralCondition } from '../literal-condition.mts';
import { parsedExpression } from '../../test-support/parsing/parsed.mts';

const KNOWN = [
  'null == undefined',
  'undefined != null',
  '1 == 1',
  '1 != 2',
  '"a" === "b"',
  '"a" !== "b"',
  '"a" < "b"',
  '1 < 2',
  '"a" <= "b"',
  '1 <= 2',
  '"a" > "b"',
  '1 > 2',
  '"a" >= "b"',
  '1 >= 2',
  '"a" + 1',
  '1 + "a"',
  '1 + 2',
  '3 - 1',
  '3 * 2',
  '4 / 2',
  '5 % 2',
  '!true',
  '-1',
  '+"1"',
  '~1',
  'typeof 1',
  'void anything',
  'undefined',
  'NaN',
  'Infinity',
  '`plain`',
  'false && anything',
  'true || anything',
  '1 ?? anything',
  'null ?? 1',
  'true && 1',
  'true ? 1 : anything',
  'false ? anything : 2',
];
const UNKNOWN = [
  '1 == "1"',
  '1 != "1"',
  'null == 0',
  'anything == 1',
  '1 < anything',
  '2 ** 3',
  '!anything',
  'delete a.b',
  '/x/',
  '10n',
  '`a${b}`',
  'anything',
  'anything && false',
  'null ?? anything',
  'anything ? 1 : 2',
  'call()',
  `${'!'.repeat(60)}true`,
];

describe('isLiteralCondition', () => {
  it.each(KNOWN)('knows the value of %s', (code) => {
    expect(isLiteralCondition(parsedExpression(code))).toBe(true);
  });

  it.each(UNKNOWN)('cannot know the value of %s', (code) => {
    expect(isLiteralCondition(parsedExpression(code))).toBe(false);
  });

  it('knows nothing about a missing condition', () => {
    expect(isLiteralCondition(undefined)).toBe(false);
  });
});
