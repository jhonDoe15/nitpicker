import { describe, expect, it } from 'vitest';
import { readJvmDefinitions } from './jvm-definitions.mts';
import { tokenizeJvm } from './tokens/jvm-tokens.mts';

function summary(source: string, kotlin = false) {
  return readJvmDefinitions(source, { kotlin }).definitions.map(
    ({ kind, name, qualifier, line, exported, literal, entry }) =>
      [
        kind,
        qualifier ?? name,
        `line ${String(line)}`,
        exported ? 'exported' : 'private',
        ...(literal === undefined ? [] : [literal ? 'literal' : 'computed']),
        ...(entry ? ['entry'] : []),
      ].join(' '),
  );
}

const JAVA = `package shop.money;

import java.util.Map;
import static shop.util.Strings.trim;
import shop.util.*;

@Deprecated
public final class Money {
  public static final String CURRENCY = "EUR";
  private static final int SCALE = 2 + 1;
  private static final Runnable LOG = () -> { System.out.println(); };
  private final long cents;
  static { System.out.println("loaded"); }
  public Money(long cents) { this.cents = cents; }
  public static Money of(@Size(max = 3) final long cents) { return new Money(cents); }
  public static Money of(int cents) { return new Money(cents); }
  private static String format(Map<String, Integer> totals) { return totals + CURRENCY; }
  public long cents() { return cents; }
  public static void main(String[] args) {}
}

interface Pricing { int LIMIT = 5; static int twice(int x) { return x * 2; } int price(); }
enum Color { RED; static Color parse(String s) { return RED; } }
record Point(int x, int y) { static Point origin() { return new Point(0, 0); } }
@interface Marker {}
`;

const KOTLIN = `@file:JvmName("Util")
package shop.util

import shop.money.Money as Cash
import shop.money.*

const val GREETING = "hi"
val TIMEOUT: Int = 30
private val logger = mu.KotlinLogging.logger {}
val banner = "\${GREETING}!"

@JvmStatic
fun <T> List<T>.second(): T = this[1]

fun trim(s: String) =
    s.trim()

fun trim(s: String, n: Int = 1): String {
    return s.trim()
}

data class Pair2(val a: Int, val b: Int)

object Registry {
    const val MAX = 3
    fun lookup(name: String): String? = null
}

class Shop(val name: String) {
    fun instance() = 1
    companion object Factory {
        fun create(): Shop = Shop("x")
        @JvmStatic fun main(args: Array<String>) {}
    }
}

enum class Kind { A, B }
typealias Names = List<String>
fun interface Action { fun run() }
annotation class Tag
`;

describe('readJvmDefinitions', () => {
  it('reads the package and imports of a Java file', () => {
    const { packageName, imports } = readJvmDefinitions(JAVA);

    expect({ packageName, imports }).toEqual({
      packageName: 'shop.money',
      imports: [
        { path: 'java.util.Map', wildcard: false, static: false },
        { path: 'shop.util.Strings.trim', wildcard: false, static: true },
        { path: 'shop.util', wildcard: true, static: false },
      ],
    });
  });

  it('lists top-level Java types with their static methods and constants, not instance members', () => {
    expect(summary(JAVA)).toEqual([
      'class Money line 7 exported entry',
      'const Money.CURRENCY line 9 exported literal',
      'const Money.SCALE line 10 private literal',
      'const Money.LOG line 11 private computed',
      'function Money.of(long) line 15 exported',
      'function Money.of(int) line 16 exported',
      'function Money.format line 17 private',
      'function Money.main line 19 exported entry',
      'interface Pricing line 22 exported',
      'const Pricing.LIMIT line 22 exported literal',
      'function Pricing.twice line 22 exported',
      'enum Color line 23 exported',
      'function Color.parse line 23 exported',
      'class Point line 24 exported',
      'function Point.origin line 24 exported',
      'type Marker line 25 exported',
    ]);
  });

  it('lists Kotlin top-level declarations and the members of objects and companion objects', () => {
    expect(summary(KOTLIN, true)).toEqual([
      'const GREETING line 7 exported literal',
      'const TIMEOUT line 8 exported literal',
      'const logger line 9 private computed',
      'const banner line 10 exported computed',
      'function second line 12 exported',
      'function trim(String) line 15 exported',
      'function trim(String,Int) line 18 exported',
      'class Pair2 line 22 exported',
      'class Registry line 24 exported',
      'const Registry.MAX line 25 exported literal',
      'function Registry.lookup line 26 exported',
      'class Shop line 29 exported entry',
      'function Shop.create line 32 exported',
      'function Shop.main line 33 exported entry',
      'enum Kind line 37 exported',
      'type Names line 38 exported',
      'interface Action line 39 exported',
      'type Tag line 40 exported',
    ]);
  });

  it('gives a static member the name other files use for it and keeps its whole text', () => {
    const [, currency] = readJvmDefinitions(JAVA).definitions;

    expect(currency).toEqual({
      name: 'CURRENCY',
      kind: 'const',
      owner: 'Money',
      supertypes: '',
      qualifier: 'Money.CURRENCY',
      line: 9,
      lines: 1,
      exported: true,
      exportNames: ['Money.CURRENCY'],
      tokens: ['public', 'static', 'final', 'String', 'CURRENCY', '=', '"EUR"', ';'],
      text: 'public static final String CURRENCY = "EUR" ;',
      usedLocally: true,
      literal: true,
      start: 36,
      end: 44,
    });
  });

  it('marks functions as overloads, and counts a Kotlin string template as a local use', () => {
    const definitions = readJvmDefinitions(KOTLIN, { kotlin: true }).definitions;
    const byName = new Map(definitions.map((definition) => [definition.name, definition]));

    expect([
      byName.get('GREETING')?.['usedLocally'],
      byName.get('TIMEOUT')?.['usedLocally'],
      byName.get('second')?.['overloads'],
      byName.get('GREETING')?.['overloads'],
    ]).toEqual([true, false, true, undefined]);
  });
});

describe('readJvmDefinitions on Kotlin layout', () => {
  it('keeps an expression that continues on the next line in its function', () => {
    const source = [
      'package shop',
      '',
      'fun ok(x: String?) = x != null &&',
      '    value.isNotEmpty()',
      'fun create() =',
      '    object : Runnable { override fun run() {} }',
      'object Limits { const val MAX = 5 }',
      'expect fun platform(): String',
      'var counter = 0',
      '',
    ].join('\n');
    const parsed = readJvmDefinitions(source, { kotlin: true });

    expect([
      parsed.definitions.map(({ qualifier, name, text }) => `${qualifier ?? name}: ${text}`),
      [...parsed.memberNames].sort(),
    ]).toEqual([
      [
        'ok: fun ok ( x : String ? ) = x != null && value . isNotEmpty ( )',
        'create: fun create ( ) = object : Runnable { override fun run ( ) { } }',
        'Limits: object Limits { const val MAX = 5 }',
        'Limits.MAX: const val MAX = 5',
      ],
      ['Limits', 'MAX', 'counter', 'create', 'ok', 'platform'],
    ]);
  });

  it('reads Java annotations after modifiers and leaves several declarators out', () => {
    const source =
      'class A {\n  public static @Deprecated String f() { return ""; }\n  static final int X = 1, Y = 2;\n}\n';

    expect(summary(source)).toEqual(['class A line 1 exported', 'function A.f line 2 exported']);
  });

  it('reads members of nested types only when asked, keeping private and companion types out', () => {
    const java =
      'class A {\n  static class B { static final int X = 1;\n    interface C { int Y = 2; } }\n' +
      '  private static class D { static final int Z = 3; }\n}\n';
    const kotlin =
      'class K {\n  object O { const val P = 1 }\n  companion object { const val Q = 2 }\n}\n';
    const names = (source: string, options?: { kotlin?: true | false; nested?: true | false }) =>
      readJvmDefinitions(source, options).definitions.map(
        ({ owner, name }) => `${String(owner)}.${name}`,
      );

    expect(names(java)).toEqual(['undefined.A']);
    expect(names(java, { nested: true })).toEqual(['undefined.A', 'A.B.X', 'A.B.C.Y']);
    expect(names(kotlin, { kotlin: true, nested: true })).toEqual(['undefined.K', 'K.Q', 'K.O.P']);
  });
});

describe('tokenizeJvm', () => {
  it('keeps each string, text block and character literal as one token and drops comments', () => {
    const source = 'a = """\n  x " y\n""" + "q\\"r" + \'"\' /* c */ // d\n+ 1_000L';

    expect(tokenizeJvm(source).map(({ text }) => text)).toEqual([
      'a',
      '=',
      '"""\n  x " y\n"""',
      '+',
      '"q\\"r"',
      '+',
      "'\"'",
      '+',
      '1_000L',
    ]);
  });

  it('reads Kotlin nested comments and templates that hold quotes and braces', () => {
    const source = `/* a /* b */ c */ val s = "\${ "}" + x } $y" + 1..2`;

    expect(tokenizeJvm(source, { kotlin: true }).map(({ text }) => text)).toEqual([
      'val',
      's',
      '=',
      `"\${ "}" + x } $y"`,
      '+',
      '1',
      '..',
      '2',
    ]);
  });

  it('ends a Java block comment at the first close and leaves a dollar brace in a Java string alone', () => {
    const source = `/* a /* b */ int x = "\${";\nint y;`;

    expect(tokenizeJvm(source).map(({ text }) => text)).toEqual([
      'int',
      'x',
      '=',
      `"\${"`,
      ';',
      'int',
      'y',
      ';',
    ]);
  });

  it('marks a type the framework discovers by annotation as an entry, also through a nested type', () => {
    const source = [
      'package plugin;',
      '',
      '@hudson.Extension(ordinal = 1)',
      'public class AuditListener {}',
      '',
      '@Mojo(name = "check")',
      'public class CheckMojo {}',
      '',
      'public class Builder {',
      '  @Extension',
      '  public static class DescriptorImpl {}',
      '}',
      '',
      '@Deprecated',
      'public class Helper {}',
      '',
      'public class Wiring {',
      '  @Extension(optional = true) public static Object field;',
      '  @Plugin void register() {}',
      '}',
      '',
    ].join('\n');

    expect(summary(source)).toEqual([
      'class AuditListener line 3 exported entry',
      'class CheckMojo line 6 exported entry',
      'class Builder line 9 exported entry',
      'class Helper line 14 exported',
      'class Wiring line 17 exported',
    ]);
  });

  it('reads an entry type whose discovery annotation is followed by more annotations and modifiers', () => {
    const source = [
      'package plugin;',
      '',
      '@Extension @Named("a") @javax.inject.Singleton public final class Stacked {}',
      '',
      '@Extension @Named("b") void notAType() {}',
      '@Extension',
    ].join('\n');

    expect(summary(source)).toEqual(['class Stacked line 3 exported entry']);
  });
});

describe('readJvmDefinitions on unfinished or unusual source', () => {
  it.each([
    ['an import at the end of the file', 'import', ['']],
    ['an import that ends in a dot', 'import a.', ['a']],
  ])('reads %s', (_case, source, paths) => {
    expect(readJvmDefinitions(source).imports.map(({ path }) => path)).toEqual(paths);
  });

  it.each([
    ['a modifier with nothing after it', 'private'],
    ['a field that the file cuts off', 'int x'],
    ['a type with a nameless member', 'class A { ; int; }'],
  ])('finds no member in %s', (_case, source) => {
    expect(summary(source).filter((line) => !line.startsWith('class'))).toEqual([]);
  });

  it.each([
    ['private', []],
    ['fun = 1', []],
    ['val (a, b) = pair', []],
    ['var (a, b) = pair', []],
    ['val = 3', []],
    ['val x', ['const x line 1 exported computed']],
    ['@[A B]\nval y = 1', ['const y line 1 exported literal']],
    ['expect class X', []],
  ])('reads the Kotlin declaration %s', (source, expected) => {
    expect(summary(source, true)).toEqual(expected);
  });
});

describe('annotation lists after a use-site target', () => {
  it('keep the declaration that follows', () => {
    expect(summary('package a\n\n@field:[A B]\nval y = 1\n\nfun g() = 1\n', true)).toEqual([
      expect.stringContaining('const y line 3'),
      expect.stringContaining('g line 6'),
    ]);
  });

  it('keep the package that follows', () => {
    const source = '@file:[JvmName("U") Suppress("x")]\npackage a\n\nfun g() = 1\n';
    const { packageName, definitions } = readJvmDefinitions(source, { kotlin: true });

    expect([packageName, definitions.map(({ name }) => name)]).toEqual(['a', ['g']]);
  });
});
