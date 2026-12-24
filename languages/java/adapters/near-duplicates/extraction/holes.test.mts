import { describe, expect, it } from 'vitest';
import { fieldInfo } from '../extract/cross/fields.mts';
import { stateProblem } from '../extract/cross/state.mts';
import { helperStyleOf } from '../extract/helper-shape/helper-style.mts';
import { nameHoles } from '../extract/helper-shape/hole-names.mts';
import { boundedHoles } from '../extract/holes/bounds.mts';
import { deferredValue, supplierOf } from '../extract/holes/deferred.mts';
import { present } from '../tree/nodes.mts';
import { javaParsing, nodeOf, nodesOf } from '../test-support/in-process/java-nodes.mts';
import type { AlignHole, NamedTypeHole } from '../extract-types.mts';

const { parseJava } = await javaParsing();

function methodIn(text: string) {
  return nodeOf(parseJava(text), 'method_declaration');
}

const DATES = 'import java.text.DateFormat;\nimport java.sql.Time;\nimport java.sql.Timestamp;\n';

function usageOf(body: string, fields = 'DateFormat format;') {
  const method = methodIn(`${DATES}class C { ${fields} void run(Time at) { ${body} } }`);
  const type = nodeOf(method, 'type_identifier', 'Time');
  const hole: NamedTypeHole = {
    key: 'T',
    kind: 'type',
    name: 'T',
    usage: 'type',
    kinds: ['declared'],
    occurrences: [{ a: type, b: type }],
  };
  return boundedHoles(method, [hole]).map(({ usage }) => usage);
}

const FORMATTED = 'format.format(at);';

describe('a differing date type that only gets formatted or compared to null', () => {
  it.each([
    ['formatted by a field', FORMATTED, 'bounded'],
    ['compared to null on the left', 'if (at == null) {}', 'bounded'],
    ['compared to null on the right', 'if (null != at) {}', 'bounded'],
    [
      'beside a lambda with inferred parameters',
      'BiConsumer f = (x, y) -> {}; format.format(at);',
      'bounded',
    ],
    [
      'beside a lambda with a bare parameter',
      'Consumer f = x -> {}; format.format(at);',
      'bounded',
    ],
    ['formatted by a local', 'DateFormat format = null; format.format(at);', 'type'],
    [
      'formatted by a lambda parameter',
      'Consumer f = (format, y) -> {}; format.format(at);',
      'type',
    ],
    [
      'formatted by a pattern binding',
      'if (o instanceof DateFormat format) {} format.format(at);',
      'type',
    ],
    [
      'formatted beside a type pattern',
      'switch (o) { case Time format -> {} } format.format(at);',
      'type',
    ],
    ['formatted through a call', 'format().format(at);', 'type'],
    ['used otherwise', 'at.getTime();', 'type'],
  ])('is bounded when %s', (_name, body, usage) => {
    expect(usageOf(body)).toEqual([usage]);
  });

  it('is not bounded when the formatter is of a type it cannot name', () => {
    expect(usageOf(FORMATTED, 'Formatter format;')).toEqual(['type']);
  });

  it('is not bounded when the formatter field is an array', () => {
    expect(usageOf(FORMATTED, 'DateFormat format[];')).toEqual(['type']);
  });
});

function deferred(member: string) {
  const unit = methodIn(`class C { ${member} }`);
  const call = present(nodesOf(unit, 'method_invocation', 'next()')[0]);
  const found = deferredValue(call, 0, {
    units: [unit],
    locals: [new Set()],
    written: [new Set()],
    wide: true,
  });
  return found && [found.type, found.typeNode?.text];
}

describe('a value that must be computed later', () => {
  it.each([
    ['a returned value', 'int run() { return next(); }', ['int', 'int']],
    ['a condition', 'void run() { if (next()) {} }', ['boolean', undefined]],
    ['a returned short', 'short run() { return next(); }', undefined],
    ['an argument', 'void run() { use(next()); }', undefined],
  ])('has a type for %s', (_name, member, expected) => {
    expect(deferred(member)).toEqual(expected);
  });

  it('is supplied by a generic supplier when it is not a primitive', () => {
    expect(supplierOf({ type: 'String' }, 'String')).toEqual({
      type: 'java.util.function.Supplier<String>',
      accessor: 'get',
    });
  });
});

describe('the fields of a class', () => {
  it('have no type the shared code can write when they are arrays', () => {
    const method = methodIn('class C { int a[], b; void run() {} }');

    expect([...fieldInfo(method)]).toEqual([
      ['a', { type: undefined, isFinal: false }],
      ['b', { type: 'int', isFinal: false }],
    ]);
  });
});

describe('the kind of shared function a method allows', () => {
  it.each([
    ['a static method', 'class C<T> { static void run() {} }', 'static'],
    ['a generic class', 'class C<T> { void run() {} }', 'instance'],
    ['a top-level class', 'class C { void run() {} }', 'static'],
    ['a static nested class', 'class O { static class C { void run() {} } }', 'static'],
    ['an inner class', 'class O { class C { void run() {} } }', 'instance'],
  ])('is read from %s', (_name, text, style) => {
    expect(helperStyleOf(methodIn(text), [])).toBe(style);
  });
});

describe('a copy that reads state of its class', () => {
  it('cannot move to a shared class', () => {
    const method = methodIn('class C { void run() { Object me = this; } }');

    expect(stateProblem(method, [])).toBe(
      'a copy uses members or state of its class that the shared class cannot reach',
    );
  });

  it('can move when it reads none', () => {
    expect(stateProblem(methodIn('class C { void run(int n) { n++; } }'), [])).toBe(undefined);
  });
});

describe('the names of the differing values', () => {
  const root = parseJava('class C { void run() { int total = 1 + 2; use(total, 3); } }');

  function holeOf(type: string, text: string, kind: 'direct' | 'deferred'): AlignHole {
    const node = nodeOf(root, type, text);
    return { key: text, pairKey: text, type: 'int', kind, occurrences: [{ a: node, b: node }] };
  }

  it('come from the variable they set or the name they are', () => {
    const holes = [
      holeOf('binary_expression', '1 + 2', 'direct'),
      holeOf('identifier', 'use', 'deferred'),
      holeOf('decimal_integer_literal', '3', 'deferred'),
    ];

    expect(nameHoles(holes, new Set())?.map(({ name }) => name)).toEqual([
      'total',
      'useSupplier',
      'valueSupplier',
    ]);
  });
});
