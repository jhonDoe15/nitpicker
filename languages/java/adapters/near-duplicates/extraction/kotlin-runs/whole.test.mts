import { beforeAll, describe, expect, it } from 'vitest';
import { present } from '../../tree/nodes.mts';
import { kotlinRun, type KotlinRun } from './test-support/kotlin-run.mts';
import { copies, copy, merged } from './test-support/whole-sources.mts';

const runs: KotlinRun[] = [];

beforeAll(async () => {
  runs.push(await kotlinRun());
});

function whole(...texts: string[]): ReturnType<KotlinRun> {
  return present(runs[0])('whole', ...texts);
}

function left(line: number, reason: string): string {
  return `--fix left F0.kt:${String(line)} near-duplicate: ${reason}`;
}

const NOT_PLAIN = 'the copies differ in code that is not a plain value';
const PLACE = 'the copies are not members of a class, an object or the file';
const MODIFIER = 'a function has an annotation or a modifier the shared function cannot repeat';
const PARAMETERS = 'a function has default values, varargs or annotated parameters';
const GENERIC = 'a function has type parameters or a receiver';

const SUSPEND = 'suspend fun';
const UNIT_RETURN = ': Unit';
const ONE = 'one';
const TWO = 'two';

function differing(first: string, second: string): string {
  return copies({ extra: first }, { extra: second });
}

function paired(first: string, second: string): string {
  return copies({ params: first }, { params: second });
}

describe('two copied Kotlin functions become one', () => {
  it('calls the shared function from both copies', () => {
    expect(whole(copies())).toEqual({ texts: [merged()], notes: [] });
  });

  it.each([
    ['members of an object', 'object O {\n', '}\n'],
    ['members of a companion object', 'class C {\ncompanion object {\n', '}\n}\n'],
  ])('works for %s', (_name, open, close) => {
    expect(whole(`${open}${copies()}${close}`)).toEqual({
      texts: [`${open}${merged()}${close}`],
      notes: [],
    });
  });

  it.each(['private fun', SUSPEND])('keeps the modifier of a %s', (head) => {
    expect(whole(copies({ head }))).toEqual({ texts: [merged({ head })], notes: [] });
  });

  it('returns the value of the shared function', () => {
    const shape = { returns: ': Int', extra: '  return total\n' };

    expect(whole(copies(shape))).toEqual({
      texts: [merged({ returns: ': Int', returned: true })],
      notes: [],
    });
  });

  it('counts a block without a return type as returning Unit', () => {
    const expected = merged({ returns: UNIT_RETURN }).replace(
      'two(ys: List<Int>): Unit',
      'two(ys: List<Int>)',
    );

    expect(whole(copies({ returns: UNIT_RETURN }, {}))).toEqual({ texts: [expected], notes: [] });
  });

  it('keeps a comment that only the second copy has', () => {
    expect(whole(differing('', '  // why\n'))).toEqual({
      texts: [merged({ comments: '  // why\n' })],
      notes: [],
    });
  });

  it('writes the line endings of the file', () => {
    const windows = (text: string): string => text.replaceAll('\n', '\r\n');

    expect(whole(windows(copies()))).toEqual({ texts: [windows(merged())], notes: [] });
  });
});

type Differing = {
  readonly lines: readonly [string, string];
  readonly parameter: string;
  readonly written: string;
  readonly values: readonly [string, string];
};

const DIFFERING: Readonly<Record<string, Differing>> = {
  'an Int local': {
    lines: ['val limit = 5', 'val limit = 6'],
    parameter: 'number: Int',
    written: 'val limit = number',
    values: ['5', '6'],
  },
  'a Long local': {
    lines: ['val limit: Long = 5L', 'val limit: Long = 6L'],
    parameter: 'number: Long',
    written: 'val limit: Long = number',
    values: ['5L', '6L'],
  },
  'a truth value': {
    lines: ['flag(true)', 'flag(false)'],
    parameter: 'flagValue: Boolean',
    written: 'flag(flagValue)',
    values: ['true', 'false'],
  },
  'a character': {
    lines: ["flag('a')", "flag('b')"],
    parameter: 'symbol: Char',
    written: 'flag(symbol)',
    values: ["'a'", "'b'"],
  },
  'a destructured text': {
    lines: ['val (a, b) = "ab"', 'val (a, b) = "cd"'],
    parameter: 'text: String',
    written: 'val (a, b) = text',
    values: ['"ab"', '"cd"'],
  },
};

describe('a differing value becomes a parameter', () => {
  it.each(Object.entries(DIFFERING))('for %s', (_name, { lines, parameter, written, values }) => {
    const source = differing(`  ${lines[0]}\n`, `  ${lines[1]}\n`);
    const expected = merged({
      parameters: `, ${parameter}`,
      body: `  ${written}\n`,
      first: `, ${values[0]}`,
      second: `, ${values[1]}`,
    });

    expect(whole(source)).toEqual({ texts: [expected], notes: [] });
  });

  it('gives each real number its own type', () => {
    const source = differing('  val f = 1.5f\n  val d = 2.5\n', '  val f = 3.5f\n  val d = 4.5\n');
    const expected = merged({
      parameters: ', number: Float, numberValue: Double',
      body: '  val f = number\n  val d = numberValue\n',
      first: ', 1.5f, 2.5',
      second: ', 3.5f, 4.5',
    });

    expect(whole(source)).toEqual({ texts: [expected], notes: [] });
  });

  it.each([
    ['used twice', '  go("a")\n  go("a")\n', '  go(text)\n  go(text)\n'],
    [
      'in a when branch',
      '  when (total) {\n    1 -> go("a")\n  }\n',
      '  when (total) {\n    1 -> go(text)\n  }\n',
    ],
  ])('passes a text %s once', (_name, first, body) => {
    const other = first.replaceAll('"a"', '"b"');
    const expected = merged({
      parameters: ', text: String',
      body,
      first: ', "a"',
      second: ', "b"',
    });

    expect(whole(differing(first, other))).toEqual({ texts: [expected], notes: [] });
  });
});

describe('copies that stay as they are', () => {
  const renamed = copies().replace('one(', 'String.one(').replace('two(', 'String.two(');
  const swapped = differing(
    '  val a = one()\n  val b = two()\n  go(a, b)\n',
    '  val c = one()\n  val d = two()\n  go(d, c)\n',
  );

  it.each([
    [
      'in an interface',
      `interface I {\n${copies()}}\n`,
      10,
      'the copies are members of an interface',
    ],
    ['in an enum', `enum class E {\n  X;\n${copies()}}\n`, 11, PLACE],
    ['in an anonymous object', `val v = object : Any() {\n${copies()}}\n`, 10, PLACE],
    ['generic', copies({ head: 'fun <T>' }), 9, GENERIC],
    ['extensions', renamed, 9, GENERIC],
    ['defaulted', paired('xs: List<Int> = listOf()', 'ys: List<Int> = listOf()'), 9, PARAMETERS],
    ['variadic', paired('vararg xs: Int', 'vararg ys: Int'), 9, PARAMETERS],
    ['annotated parameters', paired('@A xs: List<Int>', '@A ys: List<Int>'), 9, PARAMETERS],
    ['annotated', copies({ before: '@Test\n' }), 10, MODIFIER],
    ['inline', copies({ head: 'inline fun' }), 9, MODIFIER],
    ['suspending first only', copies({ head: SUSPEND }, {}), 9, 'only one copy is suspending'],
    ['suspending second only', copies({}, { head: SUSPEND }), 9, 'only one copy is suspending'],
  ])('when they are %s', (_name, source, line, reason) => {
    expect(whole(source)).toEqual({ texts: [source], notes: [left(line, reason)] });
  });

  it.each([
    [
      'shadow a name',
      copies({ extra: '  print(late)\n  val late = 1\n' }),
      11,
      'a name is read before a local of the same name is declared',
    ],
    [
      'declare a function',
      copies({ extra: '  fun inner() = 1\n' }),
      10,
      'the code declares a local function or type, or calls super or contract',
    ],
    [
      'return different types',
      copies({ returns: UNIT_RETURN }, { returns: ': Any' }),
      9,
      'the copies return different types',
    ],
    [
      'would reuse a name',
      `${copies()}\nval sharedOne = 1\n`,
      9,
      'the name of the shared function would collide',
    ],
    ['pass numbers', differing('  wait(5)\n', '  wait(6)\n'), 10, NOT_PLAIN],
    [
      'hold a wider type',
      differing('  val v: Any = "a"\n  use(v)\n', '  val v: Any = "b"\n  use(v)\n'),
      11,
      NOT_PLAIN,
    ],
    [
      'annotate a value',
      differing('  @Tag("a") val v = run()\n', '  @Tag("b") val v = run()\n'),
      10,
      NOT_PLAIN,
    ],
    [
      'match in a when',
      differing(
        '  when (total) {\n    "a" -> go()\n  }\n',
        '  when (total) {\n    "b" -> go()\n  }\n',
      ),
      12,
      NOT_PLAIN,
    ],
    ['swap a text for a name', differing('  go("a")\n', '  go(total)\n'), 10, NOT_PLAIN],
    ['call in another shape', differing('  go(total + 1)\n', '  go(total.inc())\n'), 10, NOT_PLAIN],
    ['use another operator', differing('  go(total++)\n', '  go(total--)\n'), 10, NOT_PLAIN],
    [
      'use other templates',
      differing('  go("$total")\n', '  go("$total!")\n'),
      10,
      'the copies differ in a token',
    ],
    [
      'pass other value types',
      differing('  go("a")\n', "  go('b')\n"),
      10,
      'the differing values have different types',
    ],
    [
      'call other functions',
      differing('  stop()\n', '  halt()\n'),
      10,
      'the copies call or read differently named members',
    ],
    [
      'read other constants',
      differing('  go(LEFT)\n', '  go(RIGHT)\n'),
      10,
      'the copies read differently named outer values',
    ],
    [
      'read a constant for a local',
      differing('  go(total)\n', '  go(RIGHT)\n'),
      10,
      'one copy names a local where the other names an outer value',
    ],
    ['swap locals', swapped, 12, 'the copies rename a local inconsistently'],
    [
      'call local functions',
      differing('  val f = make()\n  f()\n', '  val g = make()\n  g()\n'),
      11,
      'the differing values do not match the ones the rule found',
    ],
  ])('when they %s', (_name, source, line, reason) => {
    expect(whole(source)).toEqual({ texts: [source], notes: [left(line, reason)] });
  });

  it.each([
    [
      'have no declared type',
      'fun one(a: Int)',
      'fun two(b: Int)',
      'a function has no declared return type',
      '',
    ],
    [
      'would lose a comment',
      'fun one(a: Int): List<Int>',
      'fun two(b: Int): List<Int>',
      'a comment would be lost',
      '/* k */ ',
    ],
  ])('when expression copies %s', (_name, first, second, reason, comment) => {
    const chain = (name: string, note: string): string => {
      const items = `${name}, ${name} + ${name}, ${note}${name} * ${name}, ${name} - ${name}`;
      return `listOf(${items}).filter { it > ${name} }.map { it * ${name} }`;
    };
    const source = `${first} = ${chain('a', '')}\n\n${second} = ${chain('b', comment)}\n`;

    expect(whole(source)).toEqual({ texts: [source], notes: [left(3, reason)] });
  });

  it('when they are members of different classes', () => {
    const source = `class A {\n${copy(ONE, 'xs')}}\nclass B {\n${copy(TWO, 'ys')}}\n`;

    expect(whole(source)).toEqual({
      texts: [source],
      notes: [left(11, 'the copies are not in one class or file')],
    });
  });

  it('when they are lambdas held by properties', () => {
    const lambda = (name: string, list: string): string =>
      copy(name, list).replace(
        `fun ${name}(${list}: List<Int>) {`,
        `val ${name} = { ${list}: List<Int> ->`,
      );
    const source = `${lambda(ONE, 'xs')}\n${lambda(TWO, 'ys')}`;

    expect(whole(source)).toEqual({
      texts: [source],
      notes: [left(9, 'a copy is not a plain function')],
    });
  });

  it('when they are in different files', () => {
    const texts = [copy(ONE, 'xs'), copy(TWO, 'ys')];

    expect(whole(...texts)).toEqual({
      texts,
      notes: ['--fix left F1.kt:1 near-duplicate: the copies are in different files'],
    });
  });
});
