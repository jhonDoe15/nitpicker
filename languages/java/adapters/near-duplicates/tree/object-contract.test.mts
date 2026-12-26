import { beforeAll, describe, expect, it } from 'vitest';
import { javaParser, kotlinParser, type JvmParser } from '../test-support/parse-jvm.mts';
import { reportedSymbols } from './test-support/reported-symbols.mts';
import { present } from './nodes.mts';

let parse: JvmParser | undefined;
let parseKotlin: JvmParser | undefined;

beforeAll(async () => {
  parse = await javaParser();
  parseKotlin = await kotlinParser();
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

  it('skips hashCode methods that start or end with another number', () => {
    const left = hashOf('stampedAt', 'madeAt');
    const right = hashOf('seenAt', 'readAt', 7);

    expect(reported(left, right)).toEqual([]);
  });

  it('still reports hashCode methods that look a value up', () => {
    const left = hashOf('stampedAt', 'madeAt');
    const right = () => left().replace('+ 1;', '+ table.seedOf(stampedAt);');

    expect(reported(right, () => right().replace('+ table', '+ rows'))).toEqual([
      'StampB.hashCode()',
    ]);
  });
});

type Equals = {
  readonly fields: readonly string[];
  readonly local?: string;
  readonly objects?: string;
  readonly read?: readonly string[];
  readonly isRecord?: boolean;
  readonly body?: (owner: string, local: string) => string;
};

const CAST = (
  owner: string,
  local: string,
) => `    if (o == null || getClass() != o.getClass()) return false;
    ${owner} ${local} = (${owner}) o;`;
const GENERIC = (
  owner: string,
  local: string,
) => `    if (o == null || getClass() != o.getClass()) return false;
    ${owner}<?> ${local} = (${owner}<?>) o;`;
const PATTERN = (owner: string, local: string) =>
  `    if (o == null || !(o instanceof ${owner} ${local})) return false;`;
const VARIABLE = (
  owner: string,
  local: string,
) => `    if (o == null || getClass() != o.getClass()) return false;
    var ${local} = (${owner}) o;`;

const OTHER_TYPE = (
  owner: string,
  local: string,
) => `    if (o == null || getClass() != o.getClass()) return false;
    Snapshot ${local} = Snapshot.of(${owner}.class, o);`;

function recordHeader(owner: string, fields: readonly string[]): string {
  return `public record ${owner}(${fields.map((field) => `String ${field}`).join(', ')}) {`;
}

function classHeader(owner: string, fields: readonly string[]): string {
  const declared = fields.map((field) => `  private String ${field.replace('this.', '')};`);
  return [`public class ${owner} {`, ...declared].join('\n');
}

function equalsOf(
  owner: string,
  {
    fields,
    local = 'that',
    objects = 'Objects',
    read = fields,
    isRecord = false,
    body = CAST,
  }: Equals,
): string {
  const tests = fields.map(
    (field, index) => `${objects}.equals(${field}, ${local}.${String(read[index])})`,
  );
  return `package demo;

import java.util.Objects;

${isRecord ? recordHeader(owner, fields) : classHeader(owner, fields)}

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
    [
      'fields read through this',
      { fields: ['this.assignment'], read: ['assignment'] },
      { fields: ['this.process'], read: ['process'] },
    ],
    ['the components of a record', { ...build, isRecord: true }, { ...wrapper, isRecord: true }],
    ['a class and a record', build, { ...wrapper, isRecord: true }],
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
    [
      'compare a record component with another one of the argument',
      { fields: ['assignment', 'agent'], isRecord: true },
      { fields: ['process', 'agent'], read: ['agent', 'agent'], isRecord: true },
    ],
    [
      'compare a record component with another one, and the other is a class',
      { fields: ['assignment', 'agent'] },
      { fields: ['process', 'agent'], read: ['agent', 'agent'], isRecord: true },
    ],
    [
      'read the components of a local of another type',
      { ...build, isRecord: true, body: OTHER_TYPE },
      { ...wrapper, isRecord: true, body: OTHER_TYPE },
    ],
    [
      'read the fields of a local of another type',
      { ...build, body: OTHER_TYPE },
      { ...wrapper, body: OTHER_TYPE },
    ],
    ['call another type', build, { ...wrapper, objects: 'Texts' }],
  ])('are still reported when they %s', (_name, left: Equals, right: Equals) => {
    expect(reportedEquals(left, right)).toEqual(['Wrapper.equals(Object)']);
  });
});

describe('equals methods of unrelated Kotlin classes', () => {
  function equalsIn(owner: string, field: string, cast: string): string {
    return `package demo

class ${owner}(private val ${field}: String) {
  override fun equals(other: Any?): Boolean {
    if (this === other) return true
    if (javaClass != other?.javaClass) return false
    ${cast}
    return super.equals(other)
  }
}
`;
  }

  it.each([
    [
      'smart cast',
      (owner: string, field: string) =>
        `other as ${owner}\n    if (${field} != other.${field}) return false`,
    ],
    [
      'safe cast with a way out',
      (owner: string, field: string) =>
        `val that = other as? ${owner} ?: return false\n    if (${field} != that.${field}) return false`,
    ],
  ])('stay silent when they read their fields through a %s', (_name, cast) => {
    const files = {
      'src/demo/Build.kt': equalsIn('Build', 'assignment', cast('Build', 'assignment')),
      'src/demo/Wrapper.kt': equalsIn('Wrapper', 'process', cast('Wrapper', 'process')),
    };

    expect(reportedSymbols(present(parseKotlin), files)).toEqual([]);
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

  it('stay silent in hashCode of unrelated classes', () => {
    expect(reported(sumOf('hashCode', fields, left), sumOf('hashCode', fields, right))).toEqual([]);
  });

  it('are still reported in toString', () => {
    expect(reported(sumOf('toString', fields, left), sumOf('toString', fields, right))).toEqual([
      'StampB.toString()',
    ]);
  });

  it('are still reported inside a loop of hashCode that is not shared', () => {
    const inLoop = (head: string, before: string) =>
      sumOf('hashCode', fields, `${before}\n    ${head} {`);
    const closed = (method: Method) => () =>
      method().replace('    return result;', '    total += result; }\n    return total;');

    expect(
      reported(
        closed(inLoop('for (Part part : parts)', left)),
        closed(inLoop('while (source.next())', right)),
      ),
    ).toEqual(['StampB.hashCode()']);
  });

  it('are still reported with a loop in hashCode', () => {
    const body = (before: string) => () =>
      sumOf('hashCode', fields, before)().replace(
        '    return result;',
        '    for (String part : parts) { result += part.length(); }\n    return result;',
      );

    expect(reported(body(left), body(right))).toEqual(['StampB.hashCode()']);
  });

  it('stay silent with a null check in hashCode', () => {
    const body = (before: string) => () =>
      sumOf('hashCode', fields, before)().replace(
        '    return result;',
        '    if (extra != null) { result += extra.hashCode(); }\n    return result;',
      );

    expect(reported(body(left), body(right))).toEqual([]);
  });

  it('are still reported in other methods', () => {
    expect(reported(sumOf('weigh', fields, left), sumOf('weigh', fields, right))).toEqual([
      'StampB.weigh()',
    ]);
  });
});
