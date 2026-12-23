import { beforeAll, describe, expect, it } from 'vitest';
import { nearDuplicateFindings } from './test-support/engine-views.mts';
import { javaParser, type JvmParser } from './test-support/parse-jvm.mts';
import { present } from './tree/nodes.mts';

let parse: JvmParser | undefined;

beforeAll(async () => {
  parse = await javaParser();
});

function stamp(name: string, method: (name: string) => string): string {
  return `package demo;\n\npublic final class ${name} {\n${method(name)}}\n`;
}

function hashOf(first: string, second: string, offset = 1, name = 'hashCode') {
  return () => `  private long ${first};
  private long ${second};

  public int ${name}() {
    int result = 17;
    result = 31 * result + Long.hashCode(${first});
    result = 31 * result + Long.hashCode(${second});
    return result + ${offset};
  }
`;
}

function reported(
  left: (name: string) => string,
  right: (name: string) => string,
): (string | undefined)[] {
  const files = { 'src/demo/StampA.java': 'StampA', 'src/demo/StampB.java': 'StampB' };
  const units = Object.entries(files).flatMap(([file, name], index) =>
    present(parse)(stamp(name, index === 0 ? left : right), file),
  );
  return nearDuplicateFindings(units, { analyzerName: 'structure', isExcepted: () => false }).map(
    ({ symbol }) => symbol,
  );
}

describe('Object contract methods that differ only in names', () => {
  it('skips hashCode of unrelated classes over their own fields', () => {
    expect(reported(hashOf('stampedAt', 'madeAt'), hashOf('seenAt', 'readAt'))).toEqual([]);
  });

  it('still reports the same pair under another method name', () => {
    const left = hashOf('stampedAt', 'madeAt', 1, 'weight');
    const right = hashOf('seenAt', 'readAt', 1, 'weight');

    expect(reported(left, right)).toEqual(['StampB.weight()']);
  });

  it('still reports hashCode methods that differ in a value', () => {
    const left = hashOf('stampedAt', 'madeAt');
    const right = hashOf('seenAt', 'readAt', 7);

    expect(reported(left, right)).toEqual(['StampB.hashCode()']);
  });
});
