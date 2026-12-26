import { beforeAll, describe, expect, it } from 'vitest';
import { integerSlipFindings } from '../../../../../../shared/rules/decided/slips/integer-slips.mts';
import { resultSlipFindings } from '../../../../../../shared/rules/slips/slip-findings.mts';
import {
  type GoParse,
  type RuleFindings,
  goParser,
  inPackage,
} from '../../test-support/parse-go.mts';

let parse: GoParse;

beforeAll(async () => {
  parse = await goParser();
});

function found(rule: RuleFindings, lines: readonly string[]) {
  return rule(parse(inPackage(...lines)), { analyzerName: 'facts', isExcepted: () => false }).map(
    ({ location, message }) => `${String(location?.line)}: ${message.split('. ')[0] ?? ''}`,
  );
}

describe('result-slip on Go', () => {
  it('reports an index search tested with > 0 and keeps >= 0, != -1 and a handled first index', () => {
    expect(
      found(resultSlipFindings, [
        'func pick(s, x string, items []string) bool {',
        '\tif strings.Index(s, x) > 0 {',
        '\t\treturn true',
        '\t}',
        '\tif strings.LastIndexByte(s, 1) <= 0 {',
        '\t\treturn true',
        '\t}',
        '\tif slices.Index(items, x) >= 1 {',
        '\t\treturn true',
        '\t}',
        '\tif strings.Index(s, x) >= 0 || strings.Index(s, x) != -1 {',
        '\t\treturn true',
        '\t}',
        '\treturn bytes.Index(nil, nil) > 0',
        '}',
      ]),
    ).toEqual([
      '4: `strings.Index(s, x) > 0` misses a match at position 0, because `Index` returns 0 for it and -1 for none',
      '7: `strings.LastIndexByte(s, 1) <= 0` misses a match at position 0, because `LastIndexByte` returns 0 for it and -1 for none',
      '10: `slices.Index(items, x) >= 1` misses a match at position 0, because `Index` returns 0 for it and -1 for none',
      '16: `bytes.Index(nil, nil) > 0` misses a match at position 0, because `Index` returns 0 for it and -1 for none',
    ]);
  });

  it('does not report a search of a project function, or one whose first index is handled', () => {
    expect(
      found(resultSlipFindings, [
        'func pick(s, x string, finder Finder) bool {',
        '\treturn finder.Index(s) > 0',
        '}',
        'func first(s, x string) bool {',
        '\treturn strings.Index(s, x) > 0 || s[0] == x[0]',
        '}',
        'func second(s, x string) bool {',
        '\treturn strings.Index(s, x) == 0 || strings.Index(s, x) > 0',
        '}',
      ]),
    ).toEqual([]);
  });
});

describe('integer-slip on Go', () => {
  it('reports a difference of signed or unsigned integers compared by order and a remainder test', () => {
    const lines = found(integerSlipFindings, [
      'func after(a, b int64) bool {',
      '\treturn a-b > 0',
      '}',
      'func before(a, b uint32) bool {',
      '\treturn a-b < 0',
      '}',
      'func odd(x int) bool {',
      '\treturn x%2 == 1',
      '}',
    ]);

    expect(lines.map((line: string) => line.replaceAll(/ = -?\d+/gu, ' = N'))).toEqual([
      '4: `a-b > 0` does not compare the operands: the subtraction overflows for a = N, b = N',
      '7: `a-b < 0` does not compare the operands: the subtraction overflows for a = N, b = N',
      '10: `x%2 == 1` never matches a negative value, whose remainder is negative: x = N',
    ]);
  });

  it('does not report what cannot wrap or is not an integer', () => {
    expect(
      found(integerSlipFindings, [
        'func a(a, b int64) bool { return a-b == 0 }',
        'func b(a, b uint8) bool { return a%2 == 1 }',
        'func c(x, y []int) bool { return len(x)-len(y) > 0 }',
        'func d(a, b float64) bool { return a-b > 0 }',
        'func e(a, b int64) bool { return a < b }',
        'func f(a int64, b int32) bool { x := a & 0xFF; return x-a > 0 }',
        'func g(x float64, n int) int { return int(math.Abs(x)) % n }',
        'func h(a, b int) bool {',
        '\tif a >= 0 && a < 1000 && b >= 0 && b < 1000 {',
        '\t\treturn a-b > 0',
        '\t}',
        '\treturn false',
        '}',
      ]),
    ).toEqual([]);
  });
});

describe('integer-slip on Go constants and conversions', () => {
  function slips(signature: string, expression: string): string[] {
    const lines = found(integerSlipFindings, [
      `func f(${signature}) bool { return ${expression} }`,
    ]);
    return lines.map((line) => line.replaceAll(/ = -?\d+/gu, ' = N'));
  }

  const wraps = (expression: string): string =>
    `3: \`${expression}\` does not compare the operands: the subtraction overflows for a = N`;

  it.each(['a-0x10 > 0', 'a-0b11 > 0', 'a-0o17 > 0', 'a-017 > 0', 'a-1_000 > 0', 'a-(+1) > 0'])(
    'reads the constant in %s as the type of the other side',
    (expression) => {
      expect(slips('a int32', expression)).toEqual([wraps(expression)]);
    },
  );

  it.each([
    ['a fraction', 'a int32', 'a-1.5 > 0'],
    ['a constant the type cannot hold', 'a int8', 'a-1000 > 0'],
    ['two constants converted to a wide type', 'a int32', 'int64(5)-int64(a) > 0'],
  ])('does not report %s', (_name, signature, expression) => {
    expect(slips(signature, expression)).toEqual([]);
  });

  it('reports a comparison function that returns the difference', () => {
    const lines = found(integerSlipFindings, ['func compare(a, b int32) int32 { return a - b }']);

    expect(lines.map((line) => line.replaceAll(/ = -?\d+/gu, ' = N'))).toEqual([
      '3: `a - b` is not a valid comparison result: the subtraction overflows for a = N, b = N',
    ]);
  });

  it('takes a length or capacity to be far below the largest int', () => {
    expect(
      found(integerSlipFindings, [
        'func longer(a int8, s []int) bool {',
        '\treturn len(s)-int(a) > 0',
        '}',
        'func roomier(a int8, s []int) bool {',
        '\treturn cap(s)-int(a) > 0',
        '}',
        'func fetched(a int8) bool {',
        '\treturn len(get())-int(a) > 0',
        '}',
      ]),
    ).toEqual([]);
  });

  it('skips a remainder of a call without a name', () => {
    expect(
      found(integerSlipFindings, [
        'func f(fs []func(int) int, a int) bool { return fs[0](a)%2 == 1 }',
      ]),
    ).toEqual([]);
  });

  it('names a length the way the code writes it', () => {
    expect(
      found(integerSlipFindings, [
        'func shorter(a int32, s []int) bool {',
        '\treturn int32(len(s))-a > 0',
        '}',
        'func fewer(a int32, b box) bool {',
        '\treturn int32(len(b.items))-a > 0',
        '}',
      ]),
    ).toEqual([
      '4: `int32(len(s))-a > 0` does not compare the operands: the subtraction overflows for len(s) = 0, a = -2147483648',
      '7: `int32(len(b.items))-a > 0` does not compare the operands: the subtraction overflows for len(b.items) = 0, a = -2147483648',
    ]);
  });
});
