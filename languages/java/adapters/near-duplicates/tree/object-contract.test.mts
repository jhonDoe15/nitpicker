import { beforeAll, describe, expect, it } from 'vitest';
import { javaParser, type JvmParser } from '../test-support/parse-jvm.mts';
import { reportedSymbols } from './test-support/reported-symbols.mts';
import { present } from './nodes.mts';

let parse: JvmParser | undefined;

beforeAll(async () => {
  parse = await javaParser();
});

type Method = () => string;

function stamp(name: string, method: Method): string {
  return `package demo;\n\npublic final class ${name} {\n${method()}}\n`;
}

function hashOf(first: string, second: string, offset = 1, name = 'hashCode') {
  return () => `  private long ${first};
  private long ${second};

  public int ${name}() {
    int result = 17;
    result = 31 * result + Long.hashCode(${first});
    result = 31 * result + Long.hashCode(${second});
    return result + ${String(offset)};
  }
`;
}

function reported(left: Method, right: Method): (string | undefined)[] {
  return reportedSymbols(present(parse), {
    'src/demo/StampA.java': stamp('StampA', left),
    'src/demo/StampB.java': stamp('StampB', right),
  });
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
