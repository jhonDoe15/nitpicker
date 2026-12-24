import type { Suite, TestScanned } from '../typed/discovery-types.mts';
import { describe, expect, it } from 'vitest';
import { classesOf as untypedClassesOf } from './declarations.mts';
import { functionsOf as untypedFunctionsOf } from './functions.mts';
import {
  discoverSuites as untypedDiscoverSuites,
  scanTestFile as untypedScanTestFile,
  testBodies as untypedTestBodies,
} from './test-units.mts';
import { closeOf, lineStartOf, matchingOpen, remembered } from './text-scan.mts';
import { headerBefore } from './declarations.mts';
import { levelsOf, viewOf } from './kotest/kotest-registrations.mts';
import { specNodes as untypedSpecNodes } from './kotest/kotest-specs.mts';
import { groupOf, slotOf } from '../typed/indexing.mts';

type Scanned = TestScanned | undefined;
type Named = { name: string };
type Symbolic = { symbol: string };
type ClassNode = {
  name: string;
  annotations: { name: string; args: string }[];
  supers: Named[];
  bodyOpen: number;
};
type FunctionNode = { name: string; body: { start: number; end: number; expression: boolean } };

function present(scanned: Scanned): TestScanned {
  if (scanned === undefined) {
    throw new Error('expected a scanned test file');
  }
  return scanned;
}

function scanTestFile(text: string): Scanned {
  return untypedScanTestFile(text);
}

function classesOf(scanned: Scanned): ClassNode[] {
  return untypedClassesOf(present(scanned));
}

function functionsOf(scanned: Scanned): FunctionNode[] {
  return untypedFunctionsOf(present(scanned));
}

function discoverSuites(scanned: Scanned): Suite[] {
  return untypedDiscoverSuites(present(scanned));
}

function testBodies(scanned: Scanned, suites: Suite[]): Symbolic[] {
  return untypedTestBodies(present(scanned), suites);
}

function names(items: Named[]): string[] {
  return items.map(({ name }) => name);
}
function symbols(nodes: Symbolic[]): string[] {
  return nodes.map(({ symbol }) => symbol);
}

describe('Kotlin declarations in test sources', () => {
  it('reads classes with and without a body, with supertypes and annotations', () => {
    const scanned = scanTestFile(`@Tag("slow")
@org.junit.jupiter.api.Nested
internal data class Plain(val a: Int)
open class Child<T : Any>(val x: Int) : Base<T>(), Marker, Other by delegate {
    inner class Inner
}
interface Port
object : FunSpec({ })
val reference = Plain::class
`);

    const classes = classesOf(scanned);

    expect(names(classes)).toEqual(['Plain', 'Child', 'Inner', 'Port', 'object']);
    expect(classes[0]?.annotations.map(({ name, args }) => [name, args])).toEqual([
      ['Tag', '"slow"'],
      ['Nested', ''],
    ]);
    expect(classes[0]?.bodyOpen).toBe(-1);
    expect(classes[1]?.supers.map(({ name }) => name)).toEqual(['Base', 'Marker', 'Other']);
    expect(classes[1]?.bodyOpen).toBeGreaterThan(0);
    expect(classes[3]?.bodyOpen).toBe(-1);
  });

  it('reads functions with block and expression bodies, receivers, generics and backticked names', () => {
    const scanned = scanTestFile(`class A {
    @Test fun block() { call() }
    @Test fun \`reads a name\`() = runTest {
        call()
    }
    fun <T> List<T>.extension(): Int = size
    fun abstractOne()
    fun typed(): Map<String, List<Int>> {
        return emptyMap()
    }
    fun expression() =
        call(1,
            2)
    fun next() = 1
}
`);

    const functions = functionsOf(scanned);

    expect(names(functions)).toEqual([
      'block',
      'reads a name',
      'extension',
      'typed',
      'expression',
      'next',
    ]);
    function body(fn: FunctionNode | undefined): string | undefined {
      return fn && scanned?.code.slice(fn.body.start, fn.body.end).trim();
    }
    expect(body(functions[1])).toBe('runTest {\n        call()\n    }');
    expect(body(functions[4])).toBe('call(1,\n            2)');
    expect(functions[5]?.body.expression).toBe(true);
  });

  it('ignores comments, strings and class literals when it looks for declarations', () => {
    const scanned = scanTestFile(`// class Hidden { fun hidden() {} }
val text = "class Quoted { fun quoted() {} }"
val type = String::class
class Real {
    /* @Test fun commented() {} */
    @Test fun real() { assert(true) }
}
`);

    expect(names(classesOf(scanned))).toEqual(['Real']);
    expect(names(functionsOf(scanned))).toEqual(['real']);
  });
});

describe('test discovery', () => {
  it('builds suites for JUnit classes, nested classes and every Kotest style', () => {
    const scanned = scanTestFile(`class OuterTest {
    @Test fun top() {}
    @Nested
    inner class InnerTest {
        @ParameterizedTest fun deep(value: Int) {}
    }
    fun helper() {}
}

class ShouldSpecExample : ShouldSpec({
    context("ctx") {
        should("do it") { }
        xshould("skip it") { }
    }
})

class BehaviorExample : BehaviorSpec({
    given("a") {
        \`when\`("b") {
            then("c") { }
        }
    }
    Given("d") { When("e") { Then("f") { } } }
})

class FreeExample : FreeSpec({
    "outer" - {
        "inner" { }
    }
})

class WordExample : WordSpec({
    "a thing" should {
        "work" { }
    }
    "another".config(enabled = false) { }
})

class FeatureExample : FeatureSpec({
    feature("f") { scenario("s") { } }
})

class ExpectExample : ExpectSpec({
    context("c") { expect("e") { } }
})

class PlainClass {
    fun notATest() {}
}
`);

    const suites = discoverSuites(scanned);

    expect(suites.map(({ symbol }) => symbol)).toEqual([
      'OuterTest',
      'OuterTest.InnerTest',
      'ShouldSpecExample',
      'BehaviorExample',
      'FreeExample',
      'WordExample',
      'FeatureExample',
      'ExpectExample',
    ]);
    expect(symbols(suites[0]?.nodes ?? [])).toEqual(['OuterTest.top']);
    expect(symbols(suites[2]?.nodes ?? [])).toEqual([
      'ShouldSpecExample > ctx',
      'ShouldSpecExample > ctx > do it',
      'ShouldSpecExample > ctx > skip it',
    ]);
    expect(symbols(suites[3]?.nodes ?? [])).toEqual([
      'BehaviorExample > a',
      'BehaviorExample > a > b',
      'BehaviorExample > a > b > c',
      'BehaviorExample > d',
      'BehaviorExample > d > e',
      'BehaviorExample > d > e > f',
    ]);
    expect(symbols(suites[4]?.nodes ?? [])).toEqual([
      'FreeExample > outer',
      'FreeExample > outer > inner',
    ]);
    expect(symbols(suites[5]?.nodes ?? [])).toEqual([
      'WordExample > a thing',
      'WordExample > a thing > work',
      'WordExample > another',
    ]);
    expect(symbols(suites[6]?.nodes ?? [])).toEqual([
      'FeatureExample > f',
      'FeatureExample > f > s',
    ]);
    expect(symbols(suites[7]?.nodes ?? [])).toEqual(['ExpectExample > c', 'ExpectExample > c > e']);
  });

  it('reads the leaf bodies, leaves out test factories and keeps tests registered in a loop', () => {
    const scanned = scanTestFile(`class MixedTest {
    @TestFactory fun dynamic() = listOf(1).map { dynamicTest("x") { } }
    @Test fun leaf() { }
}

class DynamicSpec : FunSpec({
    context("generated") {
        listOf(1, 2).forEach { test("case $it") { } }
    }
    test("static") { }
})
`);

    const bodies = testBodies(scanned, discoverSuites(scanned)).map(({ symbol }) => symbol);

    expect(bodies).toEqual([
      'MixedTest.leaf',
      'DynamicSpec > generated > case $it',
      'DynamicSpec > static',
    ]);
  });

  it('looks through inline wrappers, extension helpers and in-file factories', () => {
    const scanned = scanTestFile(`import io.kotest.core.spec.style.scopes.xtest as pending

class WrappedSpec : FunSpec({
    run { test("in run") { } }
    with(this) { test("in with") { } }
    apply { if (true) { test("in if") { } } }
    register()
    include(shared)
    include(sharedTests())
    beforeTest { test("not a test") { } }
    pending("aliased") { }
})

fun FunSpec.register() {
    xtest("from helper") { }
}

val shared = funSpec { test("from factory") { } }

fun sharedTests() = funSpec { test("from function") { } }
`);

    const nodes = discoverSuites(scanned).flatMap((suite) => suite.nodes);

    expect(nodes.map(({ symbol, prefix }) => `${symbol}${prefix === 'x' ? ' (x)' : ''}`)).toEqual([
      'WrappedSpec > in run',
      'WrappedSpec > in with',
      'WrappedSpec > in if',
      'WrappedSpec > aliased (x)',
      'WrappedSpec > from helper (x)',
      'WrappedSpec > from factory',
      'WrappedSpec > from function',
    ]);
  });

  it('reads test functions whose backticked names hold brackets and equals signs', () => {
    const scanned = scanTestFile(`class NamesTest {
    @Test fun \`returns empty (when none)\`() { }
    @Test fun \`maps {a=1} to [a]\`() = Unit
    @Test fun after() { }
}
`);

    expect(symbols(discoverSuites(scanned)[0]?.nodes ?? [])).toEqual([
      'NamesTest.returns empty (when none)',
      'NamesTest.maps {a=1} to [a]',
      'NamesTest.after',
    ]);
  });

  it('reads an init block and an anonymous object spec', () => {
    const scanned = scanTestFile(`class InitSpec : FunSpec() {
    init {
        test("in init") { }
    }
}

val spec = object : FunSpec({
    test("anonymous") { }
}) {}
`);

    expect(discoverSuites(scanned).flatMap(({ nodes }) => symbols(nodes))).toEqual([
      'InitSpec > in init',
      'object > anonymous',
    ]);
  });

  it('skips a generated file', () => {
    expect(
      scanTestFile('// @generated\nclass GeneratedTest { @Test fun x() {} }\n'),
    ).toBeUndefined();
  });
});

describe('Kotlin text positions', () => {
  it('reads a missing group as empty text and a missing slot as no number', () => {
    const match = /(a)?b/u.exec('b') ?? /never/u.exec('never');

    expect(match === null ? undefined : groupOf(match, 1)).toBe('');
    expect(slotOf(Int32Array.of(7), 3)).toBeNaN();
  });

  it('matches brackets of a source without precomputed tables', () => {
    expect(matchingOpen({ code: '(a)' }, 2)).toBe(0);
    expect(closeOf({ code: '(a)' }, 0)).toBe(2);
    expect(matchingOpen({ code: 'a' }, 5)).toBe(-1);
    expect(closeOf({ code: 'ab' }, 9)).toBe(2);
    expect(lineStartOf('a\nb', 0)).toBe(0);
    expect(remembered({ code: '' }, 'key', () => 4)).toBe(4);
  });

  it('reads no annotation or modifier before a closing bracket that nothing opens', () => {
    const scanned = present(scanTestFile('a) class Broken'));

    expect(headerBefore(scanned, 3)).toEqual({ annotations: [], modifiers: new Set(), start: 3 });
  });

  it('ends a declaration without a body at the next line', () => {
    const interfaceMethod = scanTestFile('interface A {\n    fun a(): Int\n    fun b() {}\n}\n');

    expect(names(functionsOf(interfaceMethod))).toEqual(['b']);
    expect(functionsOf(scanTestFile('fun a(): Int\n'))).toEqual([]);
  });

  it('keeps the outer level after closing braces that nothing opens', () => {
    const view = viewOf(present(scanTestFile('}}{}')));

    expect(levelsOf(view, { start: 0, end: 4 }).accepts(1)).toBe(true);
  });

  it('stops reading spec bodies once there are too many ranges', () => {
    const scanned = present(scanTestFile('test("one") { }'));
    const range = { start: 0, end: scanned.code.length };
    const specNodes = (count: number): unknown[] =>
      untypedSpecNodes(
        scanned,
        Array.from({ length: count }, () => range),
      );

    expect(specNodes(1)).toHaveLength(1);
    expect(specNodes(100_001)).toEqual([]);
  });
});
