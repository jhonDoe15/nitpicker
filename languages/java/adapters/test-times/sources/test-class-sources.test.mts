import { describe, expect, it } from 'vitest';
import { textOf } from '../../../../../shared/values/readers.mts';
import { temporaryProjectMaker } from '../../../../../core/test-support/temporary-roots.mts';
import { slowTestRuns, suite, type Files } from '../__tests__/slow-test-runs.mts';
import { testClassLocator } from './test-class-sources.mts';

const TEST_ROOT = 'src/test/kotlin';
const SPECS = `${TEST_ROOT}/shop/Specs.kt`;
const CART = 'class CartSpec {\n  @Test fun adds() {}\n}\n';
const OTHER = 'class OtherSpec {\n  @Test fun other() {}\n}\n';
const KOTEST = 'class CartSpec : StringSpec({\n  "adds up" { }\n})\n';

const projectWith = temporaryProjectMaker('nitpicker-test-classes-');
const { findingsFor } = slowTestRuns(TEST_ROOT);

function kotlin(...classes: readonly string[]): string {
  return `package shop\n\n${classes.join('\n')}`;
}

function located(files: Files, className: string): string | undefined {
  return testClassLocator(projectWith(files), [TEST_ROOT])(className);
}

function reported(sources: Files, base: Files | undefined, name = 'adds()') {
  const results = { test: suite('shop.CartSpec', [[name, '9']]) };
  const findings = findingsFor({
    sources,
    results,
    testRoots: [TEST_ROOT],
    ...(base === undefined ? {} : { base }),
  });
  return findings.map(({ path, location }) => [path, location?.line]);
}

describe('testClassLocator', () => {
  it.each([
    ['a second class of a Kotlin file', SPECS, kotlin(OTHER, CART), 'shop.CartSpec'],
    ['a class nested in it', SPECS, kotlin(CART), 'shop.CartSpec$Inner'],
    ['a Kotlin object', SPECS, kotlin('object Cart'), 'shop.Cart'],
    ['a class with a quoted name', SPECS, kotlin('class `my cart` {}'), 'shop.my cart'],
    ['a class in no package', SPECS, CART, 'CartSpec'],
    ['a class after a class literal', SPECS, 'val a = Any::class\nclass CartSpec', 'CartSpec'],
    [
      'a package-private Java class',
      `${TEST_ROOT}/shop/CartTests.java`,
      'package shop;\nclass Other {}\nclass CartSpec {}\n',
      'shop.CartSpec',
    ],
    [
      'a Groovy class in a package folder named like a build folder',
      `${TEST_ROOT}/shop/build/Specs.groovy`,
      'package shop.build\nclass CartSpec extends Specification {}\n',
      'shop.build.CartSpec',
    ],
  ])('finds the file that declares %s', (_case, file, text, className) => {
    expect(located({ [file]: text }, className)).toBe(file);
  });

  it('prefers the file named after the class', () => {
    const named = `${TEST_ROOT}/shop/CartSpec.kt`;

    expect(located({ [SPECS]: kotlin(CART), [named]: kotlin(CART) }, 'shop.CartSpec')).toBe(named);
  });

  it('takes the first of two files that declare the class', () => {
    const later = `${TEST_ROOT}/shop/Zeta.kt`;

    expect(located({ [later]: kotlin(CART), [SPECS]: kotlin(CART) }, 'shop.CartSpec')).toBe(SPECS);
  });

  it.each([
    ['in a comment', kotlin('// class CartSpec\n/* class CartSpec */')],
    ['in a string', kotlin('val text = "class CartSpec"')],
    ['inside another class', kotlin('class Outer {\n  class CartSpec\n}')],
    ['in another package', 'package store\nclass CartSpec\n'],
  ])('finds nothing for a class named only %s', (_case, text) => {
    expect(located({ [SPECS]: text }, 'shop.CartSpec')).toBeUndefined();
  });

  it('finds nothing in a test root that does not exist', () => {
    expect(located({}, 'shop.CartSpec')).toBeUndefined();
  });
});

describe('a slow test in a file that is not named like its class', () => {
  it('is reported at its method on a full run and when the change adds it', () => {
    const sources = { [SPECS]: kotlin(OTHER, CART) };

    expect(reported(sources, undefined)).toEqual([[SPECS, 8]]);
    expect(reported(sources, {})).toEqual([[SPECS, 8]]);
    expect(reported(sources, { [SPECS]: kotlin(OTHER) })).toEqual([[SPECS, 8]]);
  });

  it('is left out while the change leaves it as it was', () => {
    const sources = { [SPECS]: kotlin(OTHER, CART) };

    expect(reported(sources, { [SPECS]: kotlin(CART) })).toEqual([]);
    expect(reported(sources, { [`${TEST_ROOT}/shop/Old.kt`]: kotlin(CART) })).toEqual([]);
  });

  it('is left out when its class moved to a file named after it', () => {
    const named = { [`${TEST_ROOT}/shop/CartSpec.kt`]: kotlin(CART) };

    expect(reported(named, { [SPECS]: kotlin(OTHER, CART) })).toEqual([]);
  });

  it('counts a Kotest test only when its own class changed', () => {
    const sources = { [SPECS]: kotlin(OTHER, KOTEST) };
    const edited = KOTEST.replace('{ }', '{ wait() }');

    expect(reported(sources, { [SPECS]: kotlin(KOTEST) }, 'adds up')).toEqual([]);
    expect(reported(sources, { [SPECS]: kotlin(OTHER, edited) }, 'adds up')).toEqual([
      [SPECS, undefined],
    ]);
  });

  it('gets the integration test budget of the @SpringBootTest its file declares', () => {
    const boot = { [SPECS]: kotlin(`@SpringBootTest\n${CART}`) };
    const results = { test: suite('shop.CartSpec', [['adds()', '31']]) };
    const [finding] = findingsFor({ sources: boot, results, testRoots: [TEST_ROOT] });

    expect(reported(boot, undefined)).toEqual([]);
    expect(textOf(finding?.message)).toMatch(
      /^CartSpec adds\(\) took 31\.0 s; an integration test may take 30 s\. .*$/u,
    );
  });
});
