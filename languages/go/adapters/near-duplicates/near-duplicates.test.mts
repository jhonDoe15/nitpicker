import { beforeAll, describe, expect, it } from 'vitest';
import { findNearDuplicates as untypedFindNearDuplicates } from '../../../../shared/near-duplicates/engine.mts';
import { nearDuplicateFindings as untypedNearDuplicateFindings } from '../../../../shared/rules/near-duplicates/near-duplicates.mts';
import { type GoParse, goParser, inPackage } from './test-support/parse-go.mts';
import { fieldOf, listOf, textOf } from '../../../../shared/values/readers.mts';
import type { GoUnit } from './types/go-types.mts';

const nearDuplicateFindings: (
  units: readonly GoUnit[],
  context: {
    readonly analyzerName: string;
    readonly isExcepted: () => boolean;
    readonly roleOf: () => string;
  },
) => { message: string }[] = untypedNearDuplicateFindings;
const findNearDuplicates: (units: readonly GoUnit[]) => object[] = untypedFindNearDuplicates;

let parse: GoParse;

beforeAll(async () => {
  parse = await goParser();
});

function messages(...lines: readonly string[]) {
  return nearDuplicateFindings(parse(inPackage(...lines)), {
    analyzerName: 'facts',
    isExcepted: () => false,
    roleOf: () => 'production',
  }).map(({ message }) => message.split('. ')[0]);
}

function verdicts(...lines: readonly string[]) {
  return findNearDuplicates(parse(inPackage(...lines))).map((found) => ({
    verdict: fieldOf(found, 'verdict'),
    proof: fieldOf(found, 'proof'),
    units: listOf(fieldOf(found, 'units')).map((id) => {
      const name = textOf(id);
      return name.slice(name.lastIndexOf('#') + 1);
    }),
  }));
}

const SIZE_LABEL = [
  'func sizeLabel(count, limit int) string {',
  '\tif count < 0 {',
  '\t\treturn "negative"',
  '\t}',
  '\tif count > limit*2 {',
  '\t\treturn "lots"',
  '\t}',
  '\tif count > limit {',
  '\t\treturn "many"',
  '\t}',
  '\tif count == 0 {',
  '\t\treturn "none"',
  '\t}',
  '\treturn "few"',
  '}',
];

const SIZE_NAME = [
  'func sizeName(amount, max int) string {',
  '\tif amount < 0 {',
  '\t\treturn "negative"',
  '\t}',
  '\tif amount > max && amount <= max*2 {',
  '\t\treturn "many"',
  '\t}',
  '\tif amount > max*2 {',
  '\t\treturn "lots"',
  '\t}',
  '\tif amount == 0 {',
  '\t\treturn "none"',
  '\t}',
  '\treturn "few"',
  '}',
];

const SUMS = [
  'func SumInts(xs []int) int { t := 0; for _, x := range xs { if x > 0 { t += x } else { t -= 1 } }; for _, y := range xs { if y > 9 { t += y } }; return t }',
  'func SumFloats(xs []float64) float64 { t := 0.0; for _, x := range xs { if x > 0 { t += x } else { t -= 1 } }; for _, y := range xs { if y > 9 { t += y } }; return t }',
  'func SumLongs(xs []int64) int64 { t := int64(0); for _, x := range xs { if x > 0 { t += x } else { t -= 1 } }; for _, y := range xs { if y > 9 { t += y } }; return t }',
];

describe('near-duplicate on Go', () => {
  it('proves two functions the same when only the way their logic is written differs', () => {
    expect(verdicts(...SIZE_LABEL, ...SIZE_NAME)).toEqual([
      { verdict: 'same', proof: 'logic', units: ['sizeName(int,int)', 'sizeLabel(int,int)'] },
    ]);
  });

  it('names the copy and the way it differs', () => {
    expect(messages(...SIZE_LABEL, ...SIZE_NAME)).toEqual([
      'sizeName(int,int) is a copy of sizeLabel(int,int) (pkg/rules.go:3) apart from how its logic is written (a solver proved both give the same results)',
    ]);
  });

  it('does not pair a function with one whose logic differs', () => {
    const swapped = SIZE_NAME.join('\n')
      .replace('amount > max && amount <= max*2', 'amount > max')
      .replace('sizeName', 'sizeSwapped')
      .split('\n');

    expect(verdicts(...SIZE_LABEL, ...swapped)).toEqual([]);
  });

  it('skips copies that only differ by the number type, as the JVM primitive families', () => {
    expect(messages(...SUMS)).toEqual([]);
  });

  it.each([
    ['slices', 'make([]Alpha, 3)', 'make([]Beta, 3)', '[]Alpha / []Beta'],
    [
      'maps',
      'make(map[string]Alpha)',
      'make(map[string]Beta)',
      'map[string]Alpha / map[string]Beta',
    ],
    ['pointers', 'new(Alpha)', 'new(Beta)', 'Alpha / Beta'],
  ])('calls the difference a type in copies that make different %s', (_, left, right, shown) => {
    const load = (name: string, made: string) =>
      `func ${name}(source Source) int { made := ${made}; for source.Next() { source.Scan(made); if source.Failed() { return -1 } }; source.Close(made); return source.Count() }`;

    expect(messages(load('LoadB', left), load('LoadA', right))).toEqual([
      `LoadB(Source) is a copy of LoadA(Source) (pkg/rules.go:4) apart from 1 type (${shown})`,
    ]);
  });

  const CONVERTED = ['type Alpha struct{ Size int }', 'type Beta struct{ Size int }'];
  const converting = (name: string, callee: string, before = '') =>
    `func ${name}(source Source) int { ${before}made := ${callee}(source.Ptr); for source.Next() { source.Scan(made); if source.Failed() { return -1 } }; source.Close(made); return source.Count() }`;

  it.each([
    ['a pointer conversion', '(*Alpha)', '(*Beta)', '*Alpha / *Beta'],
    ['a pointer to a pointer', '(**Alpha)', '(**Beta)', '**Alpha / **Beta'],
    ['a pointer to an imported type', '(*wire.Head)', '(*wire.Tail)', '*Head / *Tail'],
    ['a conversion without a pointer', 'Alpha', 'Beta', 'Alpha / Beta'],
  ])('calls the difference a type in %s', (_, left, right, shown) => {
    const lines = [
      'import "demo/wire"',
      ...CONVERTED,
      converting('LoadB', left),
      converting('LoadA', right),
    ];

    expect(messages(...lines)).toEqual([
      `LoadB(Source) is a copy of LoadA(Source) (pkg/rules.go:7) apart from 1 type (${shown})`,
    ]);
  });

  it('skips copies that only convert to pointers of other basic types', () => {
    expect(messages(converting('LoadB', '(*int32)'), converting('LoadA', '(*uint32)'))).toEqual([]);
  });

  it('keeps types of one name in two packages apart', () => {
    const units = ['a', 'b'].flatMap((home) =>
      parse(inPackage(...CONVERTED, converting('Load', '(*Alpha)')), `${home}/rules.go`),
    );
    const [found] = nearDuplicateFindings(units, {
      analyzerName: 'facts',
      isExcepted: () => false,
      roleOf: () => 'production',
    });

    expect(found?.message).toBe(
      'Load(Source) is a copy of Load(Source) (a/rules.go:5) apart from 1 type (...*b#Alpha / ...*a#Alpha). Extract one function for both types, generic or over a shared trait or supertype, and call it from both places. Pass in what it cannot get from the type, such as a constructor. If this is intended, add {"rule":"near-duplicate","paths":["b/rules.go"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
    );
  });

  it.each([
    ['a package variable', '(*first)', '(*second)', ''],
    ['a parameter that shadows a type', '(*Alpha)', '(*Beta)', 'Alpha, Beta := first, second; '],
  ])('keeps a call through a dereferenced function variable: %s', (_, left, right, before) => {
    const lines = [
      ...CONVERTED,
      'var first, second *func(Ptr) int',
      converting('LoadB', left, before),
      converting('LoadA', right, before),
    ];

    expect(messages(...lines)).toEqual([
      expect.stringMatching(/^LoadB\(Source\) is a copy of LoadA\(Source\) .* 1 value /u),
    ]);
  });

  it('still reports a copy that differs by a number', () => {
    const [firstSum = ''] = SUMS;
    const above = firstSum.replace('SumInts', 'SumAbove').replace('y > 9', 'y > 5');

    expect(messages(firstSum, above)).toEqual([
      'SumInts([]int) is a copy of SumAbove([]int) (pkg/rules.go:4) apart from 1 value (9 / 5)',
    ]);
  });
});
