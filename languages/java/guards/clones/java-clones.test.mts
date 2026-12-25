import { afterEach, describe, expect, it } from 'vitest';
import { temporaryTrees } from '../../test-support/temporary-trees.mts';
import { javaCloneNoise } from './java-clones.mts';

const trees = temporaryTrees('nitpicker-clones-');
afterEach(trees.cleanup);

type Range = readonly [number, number];

function lineOf(source: string, marker: string): number {
  const index = source.split('\n').findIndex((line) => line.includes(marker));
  if (index < 0) {
    throw new Error(`No line holds ${marker}`);
  }
  return index + 1;
}

function range(source: string, from: string, to: string): Range {
  return [lineOf(source, from), lineOf(source, to)];
}

function isNoise(left: readonly [string, Range], right: readonly [string, Range] = left): boolean {
  const root = trees.tree({ 'A.java': left[0], 'B.java': right[0] });
  const side = (file: string, [line, endLine]: Range) => ({ file, line, endLine });
  return javaCloneNoise(root)({
    first: side('A.java', left[1]),
    second: side('B.java', right[1]),
  });
}

const STORE = `class Store {
  boolean has(String key) {
    return run(c -> c.exists(key));
  }

  /**
   * Scan keys for a prefix.
   * The sink receives every key.
   * Keys arrive in no order.
   */
  public void scan(String prefix, Consumer<String> sink) {
    var cursor = start(prefix);
    while (cursor.hasNext()) {
      sink.accept(cursor.next());
    }
    cursor.close();
  }

  @Builder
  @Getter
  static class Part {
  }
}
`;

describe('clone windows that span member boundaries', () => {
  it.each([
    ['a method tail with Javadoc and the next header', 'return run', 'public void scan', true],
    ['a window of Javadoc text only', '/**', '*/', true],
    ['a Javadoc tail with annotations and a class header', '@Builder', 'static class Part', true],
    ['statements repeated inside one member', 'var cursor', 'cursor.close', false],
    ['enough of one member past the boundary', 'return run', 'cursor.close', false],
  ])('judges %s', (_shape, from, to, expected) => {
    expect(isNoise([STORE, range(STORE, from, to)])).toBe(expected);
  });

  it('keeps adjacent whole one-statement overloads', () => {
    const source = `class Codec {
  String write(int value) {
    return encoder.text(value);
  }
  String write(long value) {
    return encoder.text(value);
  }
}
`;
    expect(isNoise([source, range(source, 'write(int', 'write(long')])).toBe(true);
    const whole: Range = [2, 7];
    expect(isNoise([source, whole])).toBe(false);
  });
});

function table(name: string, columns: readonly string[]): string {
  const fields = columns.map(
    (column) =>
      `  public final Field ${column.toUpperCase()} = createField(DSL.name("${column}"), TEXT, this);`,
  );
  return [`class ${name} {`, ...fields, '}', ''].join('\n');
}

function constants(names: readonly string[]): string {
  return ['enum Flag {', ...names.map((name) => `  ${name},`), '  LAST;', '}', ''].join('\n');
}

const RED = ['ruby', 'rose', 'wine', 'rust', 'brick', 'coral'];
const BLUE = ['navy', 'sky', 'teal', 'azure', 'cobalt', 'denim'];
const ROWS: Range = [2, 7];

describe('declaration-only clone windows', () => {
  it('drops two tables whose rows differ in names', () => {
    expect(isNoise([table('Red', RED), ROWS], [table('Blue', BLUE), ROWS])).toBe(true);
  });

  it('keeps two tables that share their rows', () => {
    expect(isNoise([table('Red', RED), ROWS], [table('Copy', RED), ROWS])).toBe(false);
  });

  it('drops lists of distinct enum constants', () => {
    const first = constants(RED.map((name) => name.toUpperCase()));
    const second = constants(BLUE.map((name) => name.toUpperCase()));
    expect(isNoise([first, ROWS], [second, ROWS])).toBe(true);
  });

  it('keeps copy-pasted enum constants', () => {
    const copied = constants(RED.map((name) => name.toUpperCase()));
    expect(isNoise([copied, ROWS], [copied, ROWS])).toBe(false);
  });

  it('drops distinct registrations inside a method', () => {
    const register = (names: readonly string[]) =>
      [
        'class Names {',
        '  void fill() {',
        ...names.map((name) => `    codes.put("${name}", "${name.slice(0, 1)}");`),
        '  }',
        '}',
        '',
      ].join('\n');
    const rows: Range = [3, 8];
    expect(isNoise([register(RED), rows], [register(BLUE), rows])).toBe(true);
    expect(isNoise([register(RED), rows], [register(RED), rows])).toBe(false);
  });
});

const VERBS = ['let', 'run', 'also', 'apply', 'with', 'use', 'repeat', 'fold', 'map', 'filter'];
const LIST: Range = [3, 14];

function wordList(name: string, words: readonly string[], factory = 'Set.of'): string {
  const rows = words.map(
    (word, index) => `      "${word}"${index < words.length - 1 ? ',' : ');'}`,
  );
  return [
    `class ${name} {`,
    '  private int calls;',
    `  private static final Set<String> ${name.toUpperCase()} =`,
    `    ${factory}(`,
    ...rows,
    `  boolean known(String word) { return ${name.toUpperCase()}.contains(word); }`,
    '}',
    '',
  ].join('\n');
}

function edited(changes: Readonly<Record<string, string>>): string[] {
  return VERBS.map((verb) => changes[verb] ?? verb);
}

describe('windows that hold one long list of literals', () => {
  it.each(['Set.of', 'List.of', 'Arrays.asList', 'ImmutableSet.of', 'Stream.of'])(
    'drops two %s lists that hold different strings',
    (factory) => {
      const inline = wordList('Inline', VERBS, factory);
      const colors = wordList('Colors', [...RED, ...BLUE].slice(0, VERBS.length), factory);
      expect(isNoise([inline, LIST], [colors, LIST])).toBe(true);
    },
  );

  it('drops two lists that share many strings but answer different questions', () => {
    const plain = [
      'let',
      'also',
      'takeIf',
      'repeat',
      'map',
      'onEach',
      'filter',
      'any',
      'run',
      'all',
    ];
    const inline = [wordList('Inline', VERBS), LIST] as const;
    expect(isNoise(inline, [wordList('Plain', plain), LIST])).toBe(true);
  });

  it('drops the rows alone, when the window starts below the call', () => {
    const rows: Range = [5, 14];
    const colors = wordList('Colors', [...RED, ...BLUE].slice(0, VERBS.length));
    expect(isNoise([wordList('Inline', VERBS), rows], [colors, rows])).toBe(true);
  });

  it('drops two lists of different numbers', () => {
    const numbers = (name: string, step: number) =>
      wordList(name, VERBS).replaceAll(/"\w+"/g, (word) => String(word.length * step));
    expect(isNoise([numbers('Ports', 7), LIST], [numbers('Codes', 11), LIST])).toBe(true);
  });

  it('drops different lists passed to a call inside a method', () => {
    const call = (words: readonly string[]) =>
      [
        'class Setup {',
        '  void fill() {',
        '    client.allow(',
        ...words.map((word, index) => `        "${word}"${index < words.length - 1 ? ',' : ');'}`),
        '  }',
        '}',
        '',
      ].join('\n');
    const rows: Range = [4, 13];
    const colors = [...RED, ...BLUE].slice(0, VERBS.length);
    expect(isNoise([call(VERBS), rows], [call(colors), rows])).toBe(true);
    expect(isNoise([call(VERBS), rows], [call(VERBS), rows])).toBe(false);
  });

  it('keeps two lists with the same strings in the same order', () => {
    const left = wordList('Inline', VERBS);
    expect(isNoise([left, LIST], [wordList('Plain', VERBS), LIST])).toBe(false);
  });

  it('keeps a copied list in which one string was changed', () => {
    const changed = wordList('Plain', edited({ apply: 'takeIf' }));
    expect(isNoise([wordList('Inline', VERBS), LIST], [changed, LIST])).toBe(false);
  });

  it('keeps copied statements that follow two different lists', () => {
    const withLogic = (name: string, words: readonly string[]) =>
      wordList(name, words).replace(
        / {2}boolean known.*\n/,
        [
          `  int score(String word) {`,
          `    int sum = ${name.toUpperCase()}.size();`,
          '    for (char letter : word.toCharArray()) {',
          '      sum = sum * 31 + letter;',
          '    }',
          '    return Math.abs(sum) % 97;',
          '  }',
          '',
        ].join('\n'),
      );
    const colors = [...RED, ...BLUE].slice(0, VERBS.length);
    const all: Range = [3, 21];
    const left = [withLogic('Inline', VERBS), all] as const;
    expect(isNoise(left, [withLogic('Colors', colors), all])).toBe(false);
  });
});

function forwarding(body: (name: string) => string): string {
  const methods = ['delete', 'get', 'put'].flatMap((name) => [
    '  @Override',
    `  public Map<String, Integer> ${name}(Request<String, Integer> request) throws XError {`,
    `    ${body(name)}`,
    '  }',
  ]);
  const header = ['abstract class Decorator implements Client {', '  protected Client inner;'];
  return [...header, ...methods, '}', ''].join('\n');
}

describe('forwarding decorator windows', () => {
  const methods: Range = [1, 14];

  it('drops windows of pure forwarders', () => {
    const source = forwarding((name) => `return inner.${name}(request);`);
    expect(isNoise([source, methods])).toBe(true);
  });

  it('keeps a forwarder that calls a different delegate method', () => {
    const source = forwarding(() => 'return inner.get(request);');
    expect(isNoise([source, methods])).toBe(false);
  });

  it('keeps methods that add logic around the delegate call', () => {
    const source = forwarding((name) => `audit(); return inner.${name}(request);`);
    expect(isNoise([source, methods])).toBe(false);
  });
});

describe('shapes that only look like declarations', () => {
  function loop(name: string, head: string): string {
    const body = ['total', 'count', 'sum', 'seen', 'last', 'first'].map(
      (word) => `      int ${word}${name} = ${name}.${word}() + 1;`,
    );
    return ['class Totals {', head, ...body, '  };', '}', ''].join('\n');
  }

  it.each([
    '  static final Function<List<Integer>, Integer> SUM = items -> {',
    '  static final Runnable RUN = new Runnable() {',
  ])('keeps renamed logic in a field: %s', (head) => {
    const rows: Range = [3, 8];
    expect(isNoise([loop('order', head), rows], [loop('bill', head), rows])).toBe(false);
  });

  it('keeps renamed logic in an enum constant body', () => {
    const source = (name: string) => loop(name, '  ONE {').replace('class Totals', 'enum Totals');
    const rows: Range = [3, 8];
    expect(isNoise([source('order'), rows], [source('bill'), rows])).toBe(false);
  });

  it('keeps a long annotation copied between one-line methods', () => {
    const lines = Array.from({ length: 8 }, (_, index) => `      select column${String(index)}`);
    const source = [
      'interface Repo {',
      '  @Query(value = """',
      ...lines,
      '      """)',
      '  List<Row> rows();',
      '}',
      '',
    ].join('\n');
    expect(isNoise([source, [2, 11]])).toBe(false);
  });

  it('checks a long nested call without backtracking', () => {
    const long = 'c'.repeat(60);
    const source = [
      'class A {',
      '  void fill() {',
      `    items.add(${long}.get());`,
      '  }',
      '  void more() {',
      '  }',
      '}',
      '',
    ].join('\n');
    const started = performance.now();
    isNoise([source, [3, 6]]);
    expect(performance.now() - started).toBeLessThan(1_000);
  });
});

function forwardsTo(delegate: string): string {
  return forwarding((name) => `return ${delegate}.${name}(request);`);
}

describe('calls that are not forwarding', () => {
  it.each(['this', 'super'])('keeps methods that call %s', (delegate) => {
    expect(isNoise([forwardsTo(delegate), [1, 14]])).toBe(false);
  });
});

describe('files that cannot be outlined', () => {
  it('keeps clones of files outside Java', () => {
    const root = trees.tree({ 'A.kt': 'val a = 1\n' });
    const side = { file: 'A.kt', line: 1, endLine: 1 };
    expect(javaCloneNoise(root)({ first: side, second: side })).toBe(false);
  });
});
