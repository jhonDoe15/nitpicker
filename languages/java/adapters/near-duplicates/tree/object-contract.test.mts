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

type Equals = {
  readonly fields: readonly string[];
  readonly local?: string;
  readonly objects?: string;
  readonly read?: readonly string[];
  readonly body?: (owner: string, local: string) => string;
};

const CAST = (owner: string, local: string) => `    if (o == null || getClass() != o.getClass()) return false;
    ${owner} ${local} = (${owner}) o;`;
const GENERIC = (owner: string, local: string) => `    if (o == null || getClass() != o.getClass()) return false;
    ${owner}<?> ${local} = (${owner}<?>) o;`;
const PATTERN = (owner: string, local: string) =>
  `    if (o == null || !(o instanceof ${owner} ${local})) return false;`;
const VARIABLE = (owner: string, local: string) => `    if (o == null || getClass() != o.getClass()) return false;
    var ${local} = (${owner}) o;`;

function equalsOf(
  owner: string,
  { fields, local = 'that', objects = 'Objects', read = fields, body = CAST }: Equals,
): string {
  const tests = fields.map(
    (field, index) => `${objects}.equals(${field}, ${local}.${String(read[index])})`,
  );
  return `package demo;

import java.util.Objects;

public class ${owner} {
${fields.map((field) => `  private String ${field.replace('this.', '')};`).join('\n')}

  public boolean equals(Object o) {
    if (this == o) return true;
${body(owner, local)}
    return ${tests.join(' && ')};
  }
}
`;
}

function reportedEquals(left: Equals, right: Equals): (string | undefined)[] {
  return reportedSymbols(present(parse), {
    'src/demo/Build.java': equalsOf('Build', left),
    'src/demo/Wrapper.java': equalsOf('Wrapper', right),
  });
}

describe('equals methods of unrelated classes', () => {
  const build = { fields: ['assignment'], local: 'work' };
  const wrapper = { fields: ['process'] };

  it.each([
    ['their own fields, read through a cast local', build, wrapper],
    ['the way a library type is written', build, { ...wrapper, objects: 'java.util.Objects' }],
    ['a cast to a generic type', { ...build, body: GENERIC }, { ...wrapper, body: GENERIC }],
    ['an inferred local', { ...build, body: VARIABLE }, { ...wrapper, body: VARIABLE }],
    [
      'the fields of a pattern local',
      { fields: ['assignment', 'agent'], body: PATTERN },
      { fields: ['process', 'host'], body: PATTERN },
    ],
    [
      'more fields than a function takes parameters',
      { fields: ['assignment', 'agent', 'stage'] },
      { fields: ['process', 'host', 'port'] },
    ],
  ])('stay silent when they differ in %s', (_name, left: Equals, right: Equals) => {
    expect(reportedEquals(left, right)).toEqual([]);
  });

  it.each([
    [
      'compare a field with another field of the argument',
      { fields: ['assignment', 'agent'] },
      { fields: ['process', 'agent'], read: ['agent', 'agent'] },
    ],
    ['call another type', build, { ...wrapper, objects: 'Texts' }],
  ])('are still reported when they %s', (_name, left: Equals, right: Equals) => {
    expect(reportedEquals(left, right)).toEqual(['Wrapper.equals(Object)']);
  });
});

function sumOf(name: string, fields: readonly string[], before: string): Method {
  return () => `  public int ${name}() {
    ${before}
    int result = ${fields.join('.length() + ')}.length();
${fields.map((field) => `    result = 31 * result + (${field} == null ? 0 : ${field}.hashCode());`).join('\n')}
    return result;
  }
`;
}

describe('some shared lines in Object contract methods', () => {
  const fields = ['a', 'b', 'c', 'd', 'e'];
  const left = 'audit.record(this);';
  const right = 'if (cached != 0) { return cached; }';

  it.each(['hashCode', 'toString'])('stay silent in %s of unrelated classes', (name) => {
    expect(reported(sumOf(name, fields, left), sumOf(name, fields, right))).toEqual([]);
  });

  it('are still reported in other methods', () => {
    expect(reported(sumOf('weigh', fields, left), sumOf('weigh', fields, right))).toEqual([
      'StampB.weigh()',
    ]);
  });
});
