import { beforeAll, describe, expect, it } from 'vitest';
import { innerIndent } from '../../extract/kotlin/align/render.mts';
import { partialExtraction } from '../../extract/kotlin/partial/partial.mts';
import { wholeExtraction } from '../../extract/kotlin/whole.mts';
import { present } from '../../tree/nodes.mts';
import { kotlinParsed, type KotlinParse } from './test-support/kotlin-request.mts';

const parsers: KotlinParse[] = [];

beforeAll(async () => {
  parsers.push(await kotlinParsed());
});

function request(first: string, second: string, engineHoles = 0): ReturnType<KotlinParse> {
  return present(parsers[0])(first, second, engineHoles);
}

const TWO_CALLS = '  a()\n  b()\n';
const OTHER_CALLS = '  b()\n  c()\n';
const ONE_CALL = '  a()\n';
const ONE = 'one';
const TWO = 'two';

const RUNS_DIFFER = 'the runs have different numbers of statements';
const NOT_WHOLE = 'a run is not a whole list of statements in the function body';
const TWO_VALUES = 'the run defines more than one value used after it';
const UNWRITTEN = 'the type of the value the run defines is not written out';
const ESCAPES = 'the run returns, breaks or continues out of itself';

function fn(name: string, body: string): string {
  return `fun ${name}() {\n${body}}`;
}

describe('a run that cannot move', () => {
  it.each([
    ['has another length', TWO_CALLS, '  a(); b()\n  c()\n', RUNS_DIFFER],
    [
      'defines two values used later',
      '  val x: Int = a()\n  val y: Int = b()\n  use(x, y)\n',
      '  c()\n  d()\n  e()\n',
      TWO_VALUES,
    ],
    ['returns to a label outside a lambda', '  a()\n  return@one\n', OTHER_CALLS, ESCAPES],
    ['breaks out of a loop around it', '  break\n  a()\n', OTHER_CALLS, ESCAPES],
    [
      'returns from a lambda without a label',
      '  list.forEach { return }\n  a()\n',
      OTHER_CALLS,
      ESCAPES,
    ],
  ])('because it %s', (_name, first, second, reason) => {
    const found = request(fn(ONE, first), fn(TWO, second));

    expect(
      partialExtraction(
        found({
          runs: [
            [2, 3],
            [7, 8],
          ],
        }),
      ),
    ).toEqual({ declined: reason });
  });

  it.each([
    ['an expression body', 'fun one() = run { a() }', fn(TWO, ONE_CALL)],
    ['a span that starts between statements', fn(ONE, ONE_CALL), fn(TWO, ONE_CALL)],
  ])('because a copy has %s', (_name, first, second) => {
    const found = request(first, second);

    expect(
      partialExtraction(
        found({
          runs: [
            [9, 9],
            [9, 9],
          ],
        }),
      ),
    ).toEqual({ declined: NOT_WHOLE });
  });

  it('because its end comes before its start', () => {
    const found = request(fn(ONE, TWO_CALLS), fn(TWO, TWO_CALLS));

    expect(
      partialExtraction(
        found({
          runs: [
            [3, 2],
            [7, 8],
          ],
        }),
      ),
    ).toEqual({ declined: NOT_WHOLE });
  });
});

describe('a value the run defines and the code after it uses', () => {
  it.each([
    ['has no written type', '  val x = a()\n  use(x)\n'],
    ['is destructured', '  val (x, y) = a()\n  use(x)\n'],
  ])('stops the move when it %s', (_name, first) => {
    const found = request(fn(ONE, first), fn(TWO, '  c()\n  d()\n'));

    expect(
      partialExtraction(
        found({
          runs: [
            [2, 2],
            [7, 7],
          ],
        }),
      ),
    ).toEqual({ declined: UNWRITTEN });
  });
});

describe('the shared parts of two runs', () => {
  it('passes a parameter read by the run', () => {
    const copy = (name: string): string => `fun ${name}(n: Int) {\n  a(n)\n  b(n)\n}`;
    const found = request(
      copy(ONE),
      copy(TWO),
    )({
      runs: [
        [2, 3],
        [7, 8],
      ],
    });
    const result = partialExtraction(found);

    expect(result.edits?.map(({ text }) => text)).toEqual([
      'sharedCopySteps(n)',
      'sharedCopySteps(n)',
      '\n\nprivate fun sharedCopySteps(n: Int) {\n  a(n)\n  b(n)\n}',
    ]);
    expect([...found.claimed]).toEqual(['sharedCopySteps']);
  });

  it('declines a value that only one run defines', () => {
    const found = request(fn(ONE, TWO_CALLS), fn(TWO, '  val x: Int = c()\n  b()\n  use(x)\n'));

    expect(
      partialExtraction(
        found({
          runs: [
            [2, 3],
            [7, 8],
          ],
        }),
      ),
    ).toEqual({
      declined: 'the copies differ in code that is not a plain value',
    });
  });
});

describe('the block of an empty function', () => {
  it('indents one step past the function', async () => {
    const found = request('fun one() {}', 'fun two() {}')({ runs: [] });
    const block = present(found.methods[0].namedChildren.at(-1)?.namedChildren[0]);

    expect(innerIndent(block, found.text, '  ')).toBe('      ');
  });
});

describe('a value that the run infers from a literal', () => {
  it('stays declared without a type at both calls', () => {
    const copy = (name: string): string => fn(name, '  var total = 5\n  a(total)\n  b(total)\n');
    const found = request(copy(ONE), copy(TWO));
    const result = partialExtraction(
      found({
        runs: [
          [2, 3],
          [8, 9],
        ],
      }),
    );

    expect(result.edits?.map(({ text }) => text)).toEqual([
      'var total = sharedCopySteps()',
      'var total = sharedCopySteps()',
      '\n\nprivate fun sharedCopySteps(): Int {\n  var total = 5\n  a(total)\n  return total\n}',
    ]);
  });
});

describe('names that do not correspond', () => {
  it('declines a name defined inside only one of the runs', () => {
    const found = request(
      fn(ONE, '  val a = 1\n  go(a)\n'),
      fn(TWO, '  val m = 2\n  val b = 1\n  go(m)\n'),
    );
    const spans = found({
      runs: [
        [2, 3],
        [8, 9],
      ],
    });

    expect(partialExtraction(spans)).toEqual({
      declined: 'a name is defined inside the run in only one copy',
    });
  });

  it('declines differing types', () => {
    const copy = (name: string, type: string): string => fn(name, `  go(x as ${type})\n`);
    const found = request(copy(ONE, 'Long'), copy(TWO, 'Short'));

    expect(wholeExtraction(found({ runs: [] }))).toEqual({
      declined: 'the copies use different types',
    });
  });
});

describe('two whole functions', () => {
  it('declines functions whose values differ in number from the rule', () => {
    const found = request(fn(ONE, '  go("a")\n'), fn(TWO, '  go("b")\n'), 2)({ runs: [] });

    expect(wholeExtraction(found)).toEqual({
      declined: 'the differing values do not match the ones the rule found',
    });
  });
});
