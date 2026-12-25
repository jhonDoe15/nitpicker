import { beforeAll, describe, expect, it } from 'vitest';
import { exceptionHint } from '../../../../shared/rules/exceptions.mts';
import { nearDuplicateFindings } from '../../../../shared/rules/near-duplicates/near-duplicates.mts';
import { javaParser, type JvmParser } from './test-support/parse-jvm.mts';
import type { Unit } from './jvm-types.mts';
import { present } from './tree/nodes.mts';

let parse: JvmParser | undefined;

beforeAll(async () => {
  parse = await javaParser();
});

function arrayHelper(type: string, boxed: string): string {
  return `  public static ${type}[] concat(${type}[]... arrays) {
    int length = 0;
    for (${type}[] array : arrays) {
      length += array.length;
    }
    ${type}[] result = new ${type}[length];
    int position = 0;
    for (${type}[] array : arrays) {
      System.arraycopy(array, 0, result, position, array.length);
      position += array.length;
    }
    ${boxed}.valueOf(result.length);
    return result;
  }
`;
}

function javaClass(name: string, body: string): string {
  return `package demo;\n\npublic final class ${name} {\n${body}}\n`;
}

function unitsOf(files: Readonly<Record<string, string>>): Unit[] {
  return Object.entries(files).flatMap(([file, text]) => present(parse)(text, file));
}

function findings(files: Readonly<Record<string, string>>) {
  return nearDuplicateFindings(unitsOf(files), {
    analyzerName: 'structure',
    isExcepted: () => false,
  });
}

function reported(files: Readonly<Record<string, string>>): (string | undefined)[] {
  return findings(files).map(({ symbol }) => symbol);
}

describe('type-specialized copy families on the JVM', () => {
  it('skips overloads of one file that differ only in primitive and boxed types', () => {
    const body = arrayHelper('int', 'Integer') + arrayHelper('long', 'Long');

    expect(reported({ 'src/demo/Arrays.java': javaClass('Arrays', body) })).toEqual([]);
  });

  it('skips copies in sibling files named after their types, with their own helpers', () => {
    const files = {
      'src/demo/Ints.java': javaClass('Ints', arrayHelper('int', 'Integer')),
      'src/demo/Longs.java': javaClass('Longs', arrayHelper('long', 'Long')),
    };

    expect(reported(files)).toEqual([]);
  });

  it('reports the same copies in files not named after their types', () => {
    const files = {
      'src/demo/Orders.java': javaClass('Orders', arrayHelper('int', 'Integer')),
      'src/demo/Invoices.java': javaClass('Invoices', arrayHelper('long', 'Long')),
    };

    expect(reported(files)).toEqual(['Orders.concat(int[])']);
  });

  it('still reports a family member with a difference besides its types', () => {
    const drifted = arrayHelper('long', 'Long').replace(
      'position += array.length',
      'position += 1',
    );
    const body = arrayHelper('int', 'Integer') + drifted;

    expect(reported({ 'src/demo/Arrays.java': javaClass('Arrays', body) })).toEqual([
      'Arrays.concat(long[])',
    ]);
  });

  it('skips the generic member of a family and a run shared by family members', () => {
    function indexOf(type: string): string {
      return `  public static int indexOf(${type}[] array, ${type} value, int start) {
    if (array == null || start < 0) {
      return -1;
    }
    for (int i = start; i < array.length; i++) {
      if (array[i] == value) {
        return i;
      }
    }
    return -1;
  }
`;
    }
    function remove(type: string, extra: string): string {
      return `  public static ${type}[] remove(${type}[] array, ${type} value, BitSet marks) {
${extra}    for (int i = 0; i < array.length; i++) {
      Counter count = counters.get(i);
      if (count != null) {
        if (count.decrementAndGet() == 0) {
          counters.remove(i);
        }
        marks.set(i);
      }
    }
    return array;
  }
`;
    }
    const body = [
      indexOf('Object'),
      indexOf('long'),
      remove('T', '    audit(array.length);\n'),
      remove('int', '    check(value > 0, "positive");\n    trace(value);\n'),
    ].join('');

    expect(reported({ 'src/demo/Arrays.java': javaClass('Arrays', body) })).toEqual([]);
  });
});

describe('copies that differ in a method reference', () => {
  const load = (name: string, made: string) => `  int ${name}(Source source, Log log) {
    int total = 0;
    while (source.next()) {
      total += source.size() * source.scale();
    }
    log.add(source.map(${made}), total);
    return total;
  }
`;

  it.each([
    ['method references', 'Alpha::of', 'Beta::of', 'Beta::of / Alpha::of'],
    [
      'the same calls as lambdas',
      'x -> Alpha.of(x)',
      'x -> Beta.of(x)',
      'x -> Beta.of(x) / x -> Alpha.of(x)',
    ],
  ])('shows both %s', (_, left, right, shown) => {
    const body = load('first', left) + load('second', right);
    const file = 'src/demo/Loads.java';

    expect(findings({ [file]: javaClass('Loads', body) }).map(({ message }) => message)).toEqual([
      [
        `Loads.second(Source,Log) is a copy of Loads.first(Source,Log) (${file}:4) apart from 1 value (${shown}).`,
        'Extract one function that takes the differing values as parameters, and call it from both places.',
        exceptionHint('near-duplicate', file),
      ].join(' '),
    ]);
  });
});

type Merge = { readonly objects?: string; readonly extra?: string; readonly factor?: string };

function mergeClass(
  name: string,
  { objects = 'Objects', extra = '', factor = 'limit' }: Merge = {},
): string {
  return `import java.util.Objects;\n${javaClass(
    name,
    `  int merge(Order left, Order right, int limit${extra}) {
    int first = ${objects}.hash(left.id(), right.id());
    int second = ${objects}.hash(left.owner(), right.owner());
    if (!${objects}.equals(left.shop(), right.shop())) {
      return first * ${factor};
    }
    left.add(${objects}.requireNonNull(right.lines()));
    return ${objects}.hash(first, second, limit);
  }
`,
  )}`;
}

describe('copies that read differently to the clone analyzer', () => {
  it.each([
    ['the same class', { objects: 'java.util.Objects' }, ['B.merge(Order,Order,int)']],
    ['another class of that name', { objects: 'com.shop.Objects' }, ['B.merge(Order,Order,int)']],
    ['a number in place of a name', { factor: '31' }, ['B.merge(Order,Order,int)']],
    ['the same names', {}, []],
    ['the same names and one more parameter', { extra: ', int unused' }, []],
  ])('are reported unless the clone analyzer sees them: %s', (_, other, symbols) => {
    const files = {
      'src/demo/A.java': mergeClass('A'),
      'src/demo/B.java': mergeClass('B', other),
    };
    const units = unitsOf(files).map((unit) => ({ ...unit, tokens: 100 }));
    const found = nearDuplicateFindings(units, {
      analyzerName: 'structure',
      isExcepted: () => false,
    });

    expect(found.map(({ symbol }) => symbol)).toEqual(symbols);
  });
});
