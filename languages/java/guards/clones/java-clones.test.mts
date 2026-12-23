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
  it('drops a method tail with Javadoc and the next header', () => {
    expect(isNoise([STORE, range(STORE, 'return run', 'public void scan')])).toBe(true);
  });

  it('drops a window of Javadoc text only', () => {
    expect(isNoise([STORE, range(STORE, '/**', '*/')])).toBe(true);
  });

  it('drops a Javadoc tail with annotations and a class header', () => {
    expect(isNoise([STORE, range(STORE, '@Builder', 'static class Part')])).toBe(true);
  });

  it('keeps statements repeated inside one member', () => {
    expect(isNoise([STORE, range(STORE, 'var cursor', 'cursor.close')])).toBe(false);
  });

  it('keeps a window that holds enough of one member past the boundary', () => {
    expect(isNoise([STORE, range(STORE, 'return run', 'cursor.close')])).toBe(false);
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

describe('files that cannot be outlined', () => {
  it('keeps clones of files outside Java', () => {
    const root = trees.tree({ 'A.kt': 'val a = 1\n' });
    const side = { file: 'A.kt', line: 1, endLine: 1 };
    expect(javaCloneNoise(root)({ first: side, second: side })).toBe(false);
  });
});
