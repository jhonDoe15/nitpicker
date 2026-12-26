import { describe, expect, it } from 'vitest';
import { slowTestRuns, suite, type Files } from '../__tests__/slow-test-runs.mts';

const TEST_ROOT = 'src/test/kotlin';
const SPECS = `${TEST_ROOT}/shop/Specs.kt`;
const NAMED = `${TEST_ROOT}/shop/CartSpec.kt`;
const CONTRACT = `${TEST_ROOT}/shop/Contract.kt`;
const CONTRACT_TEXT =
  'package shop\n\nabstract class Contract {\n  @Test fun adds() { slow() }\n}\n';
const BODY_LESS = 'class CartSpec : Contract()\n';
const sibling = (body: string): string => `class OtherSpec {\n  @Test fun adds() { ${body} }\n}\n`;

const { findingsFor } = slowTestRuns(TEST_ROOT);

function kotlin(...classes: readonly string[]): string {
  return `package shop\n\n${classes.join('\n')}`;
}

function reported(sources: Files, base: Files, className = 'shop.CartSpec') {
  const results = { test: suite(className, [['adds()', '9']]) };
  return findingsFor({ sources, base, results, testRoots: [TEST_ROOT] }).map(
    ({ path, location }) => [path, location?.line],
  );
}

const UNTOUCHED = [
  ['a class without a body', BODY_LESS],
  ['a class without a body whose superclass is from a library', 'class CartSpec : Library()\n'],
  ['a class with constructor arguments', 'class CartSpec(\n  val a: Int = 1,\n) : Library()\n'],
  ['an object', 'object CartSpec : StringSpec({\n  "adds" { }\n})\n'],
  ['a class after a class literal', 'val type = Any::class\nclass CartSpec : StringSpec({ })\n'],
  ['a class sharing its line with a declaration', 'class CartSpec : Library(); val shared = 1\n'],
] as const;

describe('a slow test beside other classes of its file', () => {
  it.each(UNTOUCHED)('is not counted when only the class after it changed: %s', (_case, own) => {
    const contract = { [CONTRACT]: CONTRACT_TEXT };
    const base = { [SPECS]: kotlin(own, sibling('a()')), ...contract };

    expect(reported({ [SPECS]: kotlin(own, sibling('b()')), ...contract }, base)).toEqual([]);
  });

  it.each(UNTOUCHED)('is not counted when only the class before it changed: %s', (_case, own) => {
    const contract = { [CONTRACT]: CONTRACT_TEXT };
    const base = { [SPECS]: kotlin(sibling('a()'), own), ...contract };

    expect(reported({ [SPECS]: kotlin(sibling('b()'), own), ...contract }, base)).toEqual([]);
  });

  it('is not counted when an annotation of the class after it changed', () => {
    const own = 'class CartSpec : Library()\n';

    expect(
      reported(
        { [SPECS]: kotlin(own, `@Tag("b")\n${sibling('a()')}`) },
        { [SPECS]: kotlin(own, sibling('a()')) },
      ),
    ).toEqual([]);
  });

  it('is not counted for a class with a quoted name when only another class changed', () => {
    const own = 'class `cart spec` : StringSpec({ })\n';

    expect(
      reported(
        { [SPECS]: kotlin(own, sibling('b()')) },
        { [SPECS]: kotlin(own, sibling('a()')) },
        'shop.cart spec',
      ),
    ).toEqual([]);
  });

  it('is counted in a class the change adds, also next to one with the same method', () => {
    const added = 'class CartSpec {\n  @Test fun adds() { a() }\n}\n';

    expect(
      reported({ [SPECS]: kotlin(sibling('a()'), added) }, { [SPECS]: kotlin(sibling('a()')) }),
    ).toEqual([[SPECS, 8]]);
  });

  it.each([
    ['superclass', 'class CartSpec : FunSpec({ })\n', 'class CartSpec : SlowBase({ })\n'],
    ['annotation', 'class CartSpec : FunSpec({ })\n', '@Isolate\nclass CartSpec : FunSpec({ })\n'],
    ['superclass argument', 'class CartSpec : Library(1)\n', 'class CartSpec : Library(2)\n'],
  ])('is counted when the %s of its class changed', (_part, before, after) => {
    expect(reported({ [SPECS]: kotlin(after) }, { [SPECS]: kotlin(before) })).toEqual([
      [SPECS, undefined],
    ]);
  });
});

describe('a slow test whose class has no source in the project', () => {
  it('is not counted as changed', () => {
    expect(reported({}, {}, 'shop.GeneratedSpec')).toEqual([]);
  });
});

describe('an inherited slow test', () => {
  it('is reported at the superclass method, not at the same method of the next class', () => {
    const sources = { [SPECS]: kotlin(BODY_LESS, sibling('a()')), [CONTRACT]: CONTRACT_TEXT };

    expect(reported(sources, { [CONTRACT]: CONTRACT_TEXT })).toEqual([[CONTRACT, 4]]);
  });

  it.each([
    [SPECS, NAMED],
    [`${TEST_ROOT}/shop/Old.kt`, SPECS],
  ])('is not counted when its class only moved from %s to %s', (from, to) => {
    const contract = { [CONTRACT]: CONTRACT_TEXT };
    const text = kotlin('class CartSpec : Contract() { }\n');

    expect(reported({ [to]: text, ...contract }, { [from]: text, ...contract })).toEqual([]);
  });
});
