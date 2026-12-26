import { beforeAll, describe, expect, it } from 'vitest';
import type { Node } from 'web-tree-sitter';
import {
  bodyOf,
  declaredNames,
  hasPlainParameters,
  isInLoop,
  isJump,
  isTypeNode,
  isWritten,
  literalTypeOf,
  localDeclarationProblem,
  modifierWords,
  modifiersProblem,
  parameterNodes,
  parameterType,
  returnTypeOf,
  roleOf,
  shadowProblem,
} from '../../extract/kotlin/syntax.mts';
import { descendants } from '../../extract/syntax.mts';
import { present } from '../../tree/nodes.mts';
import {
  functionsIn,
  identifiersIn,
  inSourceOrder,
  kotlinTree,
  type KotlinTree,
} from './test-support/kotlin-tree.mts';

const trees: KotlinTree[] = [];

beforeAll(async () => {
  trees.push(await kotlinTree());
});

function parsed(text: string): Node {
  return present(trees[0])(text);
}

function firstFunction(text: string): Node {
  return present(functionsIn(parsed(text))[0]);
}

function valueOf(literal: string): Node {
  const property = present(
    descendants(parsed(`val x = ${literal}`)).find(({ type }) => type === 'property_declaration'),
  );
  return present(property.namedChildren.at(-1));
}

const INT = 'Int';
const MODIFIERS = 'modifiers';

const LITERALS: readonly (readonly [string, string | undefined])[] = [
  ['true', 'Boolean'],
  ['false', 'Boolean'],
  ['other', undefined],
  ["'a'", 'Char'],
  ['"plain"', 'String'],
  ['"has $name"', undefined],
  ['1.5', 'Double'],
  ['1.5f', 'Float'],
  ['2F', 'Float'],
  ['1e3', undefined],
  ['7', INT],
  ['1_000', INT],
  ['7L', 'Long'],
  ['2147483648', 'Long'],
  ['99999999999999999999', undefined],
  ['0xFF', undefined],
  ['listOf()', undefined],
];

const ROLES = `
package demo

import a.b

class Box(val size: Int) {
    fun read(item: Item): Int {
        val total = item.weight
        for (x in item) {
            run { return@run }
        }
        try {
            load(name = total)
        } catch (e: Exception) {
            run(e)
        }
        return total
    }
}

object Holder
`;

const WRITES = `
fun write() {
    a = 1
    b++
    --c
    val d = -e
    f.g = 2
    h += 1
    !i
}
`;

const SIGNATURES = `
class Signatures {
    private suspend fun plain(a: Int, b: List<String>): Int {
        return a
    }
    fun bare() = 1
    fun defaulted(a: Int = 1) {}
    fun spread(vararg a: Int) {}
    fun marked(@Named a: Int) {}
    @Test
    fun annotated() {}
    inline fun inlined() {}
}
`;

describe('the Kotlin syntax queries of near-duplicate extraction', () => {
  it.each(LITERALS)('gives the literal %s the type %s', (literal, type) => {
    expect(literalTypeOf(valueOf(literal))).toBe(type);
  });

  it('tells how each identifier is used', () => {
    expect(identifiersIn(parsed(ROLES)).map((node) => `${node.text}:${roleOf(node)}`)).toEqual([
      'demo:other',
      'a:other',
      'b:other',
      'Box:other',
      'size:declaration',
      'Int:other',
      'read:other',
      'item:declaration',
      'Item:other',
      'Int:other',
      'total:declaration',
      'item:reference',
      'weight:member',
      'x:declaration',
      'item:reference',
      'run:callee',
      'run:other',
      'load:callee',
      'name:other',
      'total:reference',
      'e:declaration',
      'Exception:other',
      'run:callee',
      'e:reference',
      'total:reference',
      'Holder:other',
    ]);
  });

  it.each([
    ['class A(x: Int = D)', ['x:declaration', 'D:reference']],
    ['class A(private val x: Int)', ['x:declaration']],
    ['class A(@Id /* key */ var x: Int = D)', ['x:declaration', 'D:reference']],
    ['class A(vararg x: Int)', ['x:declaration']],
    ['fun f(x: Int = D) {}', ['x:declaration', 'D:reference']],
  ])('tells a parameter from its default in %s', (text, expected) => {
    const roles = identifiersIn(parsed(text)).map((node) => `${node.text}:${roleOf(node)}`);
    expect(roles.filter((role) => /^[xD]:/u.test(role))).toEqual(expected);
  });

  it('collects constructor parameters that have modifiers', () => {
    expect([...declaredNames(parsed('class A(private val x: Int = D, y: Int)'))]).toEqual([
      'x',
      'y',
    ]);
  });

  it('counts an assignment target and an increment or decrement as writes', () => {
    const written = identifiersIn(parsed(WRITES)).filter(isWritten);
    expect(written.map(({ text }) => text)).toEqual(['a', 'b', 'c', 'h']);
  });

  it('reads modifiers, parameters and return types of functions', () => {
    const read = functionsIn(parsed(SIGNATURES)).map((fn) => ({
      modifiers: modifierWords(fn),
      plain: hasPlainParameters(fn),
      parameters: parameterNodes(fn).map(parameterType),
      returns: returnTypeOf(fn)?.text,
      problem: modifiersProblem(fn) === undefined ? 'none' : MODIFIERS,
    }));
    const unmarked = { modifiers: [], plain: true, returns: undefined, problem: 'none' };
    expect(read).toEqual([
      {
        ...unmarked,
        modifiers: ['private', 'suspend'],
        parameters: [INT, 'List<String>'],
        returns: INT,
      },
      { ...unmarked, parameters: [] },
      { ...unmarked, plain: false, parameters: [INT] },
      { ...unmarked, plain: false, parameters: [INT] },
      { ...unmarked, plain: false, parameters: [INT] },
      { ...unmarked, modifiers: ['@Test'], parameters: [], problem: MODIFIERS },
      { ...unmarked, modifiers: ['inline'], parameters: [], problem: MODIFIERS },
    ]);
  });

  it('gives the body of a function and recognizes type nodes', () => {
    const fn = firstFunction('fun one(): Int = 1');
    expect([bodyOf(fn).text, isTypeNode(present(returnTypeOf(fn))), isTypeNode(fn)]).toEqual([
      '= 1',
      true,
      false,
    ]);
  });

  it('collects the names a function declares without the implicit ones', () => {
    const fn = firstFunction('fun f(a: Int) { val it = a; val field = it; val kept = field }');
    expect([...declaredNames(fn)].toSorted((left, right) => left.localeCompare(right))).toEqual([
      'a',
      'kept',
    ]);
  });

  it('finds jumps and whether they sit in a loop', () => {
    const root = parsed(
      'fun f() { for (x in y) { break }; continue; while (true) { break@out }; go() }',
    );
    const jumps = inSourceOrder(descendants(root))
      .filter(isJump)
      .map((node) => [node.text.split(' ')[0], isInLoop(node, root)]);
    expect(jumps).toEqual([
      ['break', true],
      ['continue', false],
      ['break@out', true],
    ]);
  });

  it.each([
    ['fun local() {}'],
    ['class Local'],
    ['object Local'],
    ['val x = object : Any() {}'],
    ['super.hashCode()'],
    ['contract { }'],
  ])('refuses code that holds %s', (statement) => {
    expect(localDeclarationProblem(bodyOf(firstFunction(`fun f() { ${statement} }`)))).toBe(
      'the code declares a local function or type, or calls super or contract',
    );
  });

  it('accepts code without local declarations', () => {
    expect(localDeclarationProblem(bodyOf(firstFunction('fun f() { check(1) }')))).toBeUndefined();
  });

  it.each([
    ['a read before a local of the same name', 'val a = count; val count = 1; val count = 2', true],
    ['a read after the local', 'val count = 1; println(count)', false],
    ['a member name before the local', 'box.count(); val count = 1', false],
  ])('judges %s', (_name, body, shadowed) => {
    const problem = shadowProblem(firstFunction(`fun f(box: Box) { ${body} }`));
    expect(problem).toBe(
      shadowed ? 'a name is read before a local of the same name is declared' : undefined,
    );
  });
});

describe('the name of a named argument', () => {
  it('is no read when a comment stands before the equals sign', () => {
    const roles = identifiersIn(parsed('fun f() { send(name /* key */ = value) }')).map((node) => [
      node.text,
      roleOf(node),
    ]);

    expect(roles.slice(-2)).toEqual([
      ['name', 'other'],
      ['value', 'reference'],
    ]);
  });
});
