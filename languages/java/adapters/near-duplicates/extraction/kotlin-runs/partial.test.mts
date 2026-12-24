import { beforeAll, describe, expect, it } from 'vitest';
import { present } from '../../tree/nodes.mts';
import { kotlinRun, type KotlinRun } from './test-support/kotlin-run.mts';
import {
  extracted,
  FIRST_TAIL,
  preambles,
  SECOND_TAIL,
  sides,
  statements,
} from './test-support/partial-sources.mts';

const TOTAL = 'total';
const NOTE = '  // why\n';

const runs: KotlinRun[] = [];

beforeAll(async () => {
  runs.push(await kotlinRun());
});

function partial(source: string): ReturnType<KotlinRun> {
  return present(runs[0])('partial', source);
}

function left(line: number, reason: string): string {
  return `--fix left F0.kt:${String(line)} near-duplicate: ${reason}`;
}

const UNTYPED = 'a value the run reads has no plain declared type';
const ONE_VALUE = 'only one run defines a value used after it';

function both(extra: string, other = extra): string {
  return sides({ extra }, { extra: other });
}

describe('a run of statements shared by two Kotlin functions', () => {
  it('moves into a function that returns the value used later', () => {
    expect(partial(sides())).toEqual({ texts: [extracted()], notes: [] });
  });

  it('returns nothing when no value is used later', () => {
    const after: [string, string] = [
      '  notify.send("a", xs.size * xs.size)\n',
      '  while (ys.isEmpty()) {\n    stop()\n  }\n',
    ];
    const expected = extracted({ after })
      .replace('val total: Int = sharedOneSteps', 'sharedOneSteps')
      .replace('val sum: Int = sharedOneSteps', 'sharedOneSteps')
      .replace('): Int {', ') {')
      .replace('  return total\n', '');

    expect(partial(sides({ after: after[0] }, { after: after[1] }))).toEqual({
      texts: [expected],
      notes: [],
    });
  });

  it('keeps suspending functions suspending', () => {
    const head = (name: string, list: string): string => `suspend fun ${name}(${list}: List<Int>)`;
    const source = sides({ head: head('one', 'xs') }, { head: head('two', 'ys') });

    expect(partial(source)).toEqual({
      texts: [extracted({ head, helper: 'private suspend fun' })],
      notes: [],
    });
  });

  it.each([
    ['a labelled return inside a lambda', '  xs.forEach { if (it > 9) return@forEach }\n'],
    ['a break inside its own loop', '  for (i in xs) { if (i > total) break }\n'],
    ['two statements on one line', '  one(); two()\n'],
    ['an assignment to a field', '  seen = total\n'],
  ])('takes %s along', (_name, line) => {
    const second = line.replaceAll('xs', 'ys').replaceAll(TOTAL, 'sum');

    expect(partial(both(line, second))).toEqual({
      texts: [extracted({ body: statements('xs', TOTAL, line) })],
      notes: [],
    });
  });

  it('keeps a comment both runs have', () => {
    expect(partial(both(NOTE))).toEqual({
      texts: [extracted({ body: statements('xs', TOTAL, NOTE) })],
      notes: [],
    });
  });

  it.each([
    ['an inferred literal', 'val k = 7', 'val m = 9', 'Int'],
    ['a declared type', 'val k: Long = load()', 'val m: Long = load()', 'Long'],
    ['a type without a value', 'val k: Int', 'val m: Int', 'Int'],
  ])('passes a local that has %s', (_name, first, second, type) => {
    const [one, two] = preambles(first, second);
    const source = sides(one, two)
      .replaceAll('total, xs.size', 'total, k')
      .replaceAll('total + xs.size', 'total + k');
    const edited = (text: string, list: string, local: string): string =>
      text
        .replaceAll(`, ${list}.size)\n  audit`, `, ${local})\n  audit`)
        .replaceAll(`+ ${list}.size)`, `+ ${local})`)
        .replaceAll(`* ${list}.size)`, `* ${local})`)
        .replaceAll(`last(), ${list}.size)`, `last(), ${local})`);
    const body = edited(statements('xs', TOTAL), 'xs', 'k');
    const expected = extracted({
      body,
      inputs: `k: ${type}, xs: List<Int>`,
      arguments: ['k, xs', 'm, ys'],
      before: [one.before, two.before],
    });

    expect(partial(edited(edited(source, 'xs', 'k'), 'ys', 'm'))).toEqual({
      texts: [expected],
      notes: [],
    });
  });

  it('passes a differing text to the shared function', () => {
    const expected = extracted({
      body: statements('xs', TOTAL, '  use(text)\n'),
      inputs: 'xs: List<Int>, text: String',
      arguments: ['xs, "a"', 'ys, "b"'],
    });

    expect(partial(both('  use("a")\n', '  use("b")\n'))).toEqual({
      texts: [expected],
      notes: [],
    });
  });

  it('writes the line endings of the file', () => {
    const windows = (text: string): string => text.replaceAll('\n', '\r\n');

    expect(partial(windows(sides()))).toEqual({ texts: [windows(extracted())], notes: [] });
  });
});

describe('runs that stay where they are', () => {
  const nullable = sides({ head: 'fun one(xs: List<Int>?)' }, { head: 'fun two(ys: List<Int>?)' });
  const [plain, other] = preambles('val k: Long = load()', 'val m: Int = load()');
  const writes = preambles('var k: Int = 1', 'var m: Int = 2');

  it.each([
    ['reading a nullable value', nullable, 13, UNTYPED],
    ['reading differently typed values', sides({}, { head: 'fun two(ys: Set<Int>)' }), 13, UNTYPED],
    [
      'only one of which is suspending',
      sides({ head: 'suspend fun one(xs: List<Int>)' }),
      13,
      'only one copy is suspending',
    ],
    [
      'nested in a block',
      sides({ before: '  if (ready) {\n', after: `  }\n${FIRST_TAIL}` }),
      15,
      'a run is not a whole list of statements in the function body',
    ],
    [
      'returning from the function',
      both('  xs.forEach { if (it > 9) return }\n', '  ys.forEach { if (it > 9) return }\n'),
      14,
      'the run returns, breaks or continues out of itself',
    ],
    [
      'declaring a contract',
      both('  contract { run() }\n'),
      14,
      'the code declares a local function or type, or calls super or contract',
    ],
    [
      'only one of which defines a value used later',
      sides({}, { after: '  while (ys.isEmpty()) {\n    stop()\n  }\n' }),
      13,
      ONE_VALUE,
    ],
    [
      'shadowing a name',
      both('  run { val log = 1\n    use(log) }\n'),
      15,
      'a name is read before a local of the same name is declared',
    ],
    [
      'losing a comment',
      both('', NOTE),
      13,
      'the second copy has comments the shared function would drop',
    ],
    [
      'differing in a number',
      both('  wait(5)\n', '  wait(6)\n'),
      14,
      'the copies differ in code that is not a plain value',
    ],
    [
      'calling local functions',
      both('  val g = make()\n  g()\n', '  val h = make()\n  h()\n'),
      15,
      'the differing values do not match the ones the rule found',
    ],
    [
      'named like the shared function',
      sides({}, { after: `${SECOND_TAIL}  sharedOneSteps()\n` }),
      13,
      'the name of the shared function would collide',
    ],
  ])('when %s', (_name, source, line, reason) => {
    expect(partial(source)).toEqual({ texts: [source], notes: [left(line, reason)] });
  });

  it.each([
    ['differently typed locals', sides(plain, other), UNTYPED],
    ['an untyped local', sides(...preambles('val k = load()', 'val m = load()')), UNTYPED],
    [
      'a delegated local',
      sides(...preambles('val k by lazy { 1 }', 'val m by lazy { 1 }')),
      UNTYPED,
    ],
    [
      'a destructured local',
      sides(...preambles('val (k, r) = load()', 'val (m, s) = load()')),
      UNTYPED,
    ],
    [
      'an undeclared name',
      sides(...preambles('log()', 'warn()')),
      'the copies read differently named outer values',
    ],
  ])('when the run reads %s', (_name, source, reason) => {
    const reading = source
      .replaceAll('total, xs.size', 'total, k')
      .replaceAll('total + xs.size', 'total + k')
      .replaceAll('total * xs.size', 'total * k')
      .replaceAll('last(), xs.size', 'last(), k')
      .replaceAll('sum, ys.size', 'sum, m')
      .replaceAll('sum + ys.size', 'sum + m')
      .replaceAll('sum * ys.size', 'sum * m')
      .replaceAll('last(), ys.size', 'last(), m');

    expect(partial(reading)).toEqual({ texts: [reading], notes: [left(15, reason)] });
  });

  it.each([
    ['assigns', '  k = total\n', '  m = sum\n'],
    ['increments', '  k++\n', '  m++\n'],
  ])('when the run %s a local declared before it', (_name, first, second) => {
    const [one, two] = writes;
    const source = sides({ ...one, extra: first }, { ...two, extra: second });

    expect(partial(source)).toEqual({
      texts: [source],
      notes: [left(16, 'a run assigns to a variable declared outside it')],
    });
  });

  it('when the two runs define different values', () => {
    const counted = (name: string, value: string): string =>
      `  val ${name}: Int = client.count(${value})\n  keep(${name}, ${name})\n`;
    const source = sides(
      { extra: counted('extra', TOTAL) },
      { extra: counted('more', 'sum'), after: '  while (more > 3) {\n    stop()\n  }\n' },
    );

    expect(partial(source)).toEqual({
      texts: [source],
      notes: [left(15, 'the runs define different values')],
    });
  });
});
