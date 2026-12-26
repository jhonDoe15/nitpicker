import { describe, expect, it } from 'vitest';
import { parseSource } from '../max-value-sums/source/source-file.mts';
import { findFallThroughs } from './branches.mts';

function java(members: string) {
  const text = `class Writer {\n${members}\n}\n`;
  return findFallThroughs(parseSource(text, { file: 'Writer.java', kotlin: false })).map(
    ({ use, name, method }) => `${method}:${name}:${use}`,
  );
}

function guarded(type: string, use: string): string {
  return `  void write(${type} value) {
    if (value == null) {
      out.append("null");
    }
    ${use}
  }`;
}

describe('the use a null fall-through names', () => {
  it.each([
    ['an element of an array', 'int[]', 'take(value[0]);', 'value[...]'],
    ['a call without arguments', 'List<String>', 'value.clear();', 'value.clear()'],
    ['a call with arguments', 'String[]', 'value.equals(other);', 'value.equals(...)'],
    ['a field read', 'Box<String>', 'take(value.size);', 'value.size'],
    ['an unboxing inside brackets', 'Integer', 'int total = 2 * (value + 1);', 'value'],
  ])('names %s', (_, type, use, shown) => {
    expect(java(guarded(type, use))).toEqual([`write:value:${shown}`]);
  });

  it('reports a local declared in a static block, which has no method name', () => {
    expect(
      java(`  static {
    Conn made = make();
    if (made == null) {
      connect();
    }
    made.query();
  }`),
    ).toEqual([':made:made.query()']);
  });
});

describe('a null fall-through on a local of a generic or array type', () => {
  it.each(['List<Conn>', 'Conn[]'])('knows a %s local is not a field', (type) => {
    expect(
      java(`  void run() {
    ${type} value = load();
    if (value == null) {
      connect();
    }
    value.clear();
  }`),
    ).toEqual(['run:value:value.clear()']);
  });
});

describe('where a null check starts a statement', () => {
  function kotlin(members: string) {
    const text = `class Writer {\n${members}\n}\n`;
    return findFallThroughs(parseSource(text, { file: 'Writer.kt', kotlin: true })).map(
      ({ line }) => line,
    );
  }

  it('reads a Kotlin check on a new line, but not one that follows an else on its own line', () => {
    const body = (lead: string) => `  fun write(value: String?) {
    ${lead}
    if (value == null) {
      out.append("null")
    }
    take(value.length)
  }`;
    expect(kotlin(body('start()'))).toEqual([4]);
    expect(kotlin(body('if (ready) start() else'))).toEqual([]);
  });

  it('skips a Java check that is the body of another if', () => {
    expect(
      java(guarded('String', 'take(value);').replace('if (value', 'if (ready) if (value')),
    ).toEqual([]);
  });
});
