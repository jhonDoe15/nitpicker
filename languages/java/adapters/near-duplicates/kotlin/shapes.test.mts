import { beforeAll, describe, expect, it } from 'vitest';
import { kotlinParser, type JvmParser } from '../test-support/parse-jvm.mts';
import { shownShape } from '../test-support/shape-views.mts';
import { present } from '../tree/nodes.mts';

const parsers: JvmParser[] = [];

beforeAll(async () => {
  parsers.push(await kotlinParser());
});

function unitsOf(text: string): string[] {
  return present(parsers[0])(text, 'A.kt').map(({ name, tree }) => `${name} ${shownShape(tree)}`);
}

function bodyOf(statement: string): string {
  const [unit] = present(parsers[0])(`fun f() { ${statement} }`, 'A.kt');
  return shownShape(present(present(unit).tree.children[2]));
}

describe('the shapes of Kotlin code', () => {
  it.each([
    ['-a(1)', 'block(evaluate(unary=-(call(name=#a() literal=1))))'],
    ['!c(1)', 'block(evaluate(unary=!(call(name=#c() literal=1))))'],
    ['-(1)(2)', 'block(evaluate(call(unary=-(literal=1) literal=2)))'],
    ['listOf<String>()', 'block(evaluate(call(name=#listOf() type=<String>)))'],
    ['f(name = x)', 'block(evaluate(call(name=#f() expression=argument:name(name=x))))'],
    ['run { x }', 'block(evaluate(call(name=#run() lambda(parameters name=x))))'],
    ['c?.d', 'block(evaluate(member=?.d(name=c)))'],
    ['++a', 'block(evaluate(update=prefix++(name=a)))'],
    ['a--', 'block(evaluate(update=postfix--(name=a)))'],
    ['a!!', 'block(evaluate(expression=!!(name=a)))'],
    ['a as Int', 'block(evaluate(expression=as(type=Int name=a)))'],
    ['do { go() } while (a)', 'block(do(block(evaluate(call(name=#go()))) name=a))'],
    [
      'try { go() } catch (e: E) { stop(e) } finally { done() }',
      'block(statement=try(block(evaluate(call(name=#go()))) statement=catch(type=E name=e ' +
        'block(evaluate(call(name=#stop() name=e)))) ' +
        'statement=finally(block(evaluate(call(name=#done()))))))',
    ],
    ['break@outer', 'block(break=outer)'],
    ['continue@outer', 'block(continue=outer)'],
    ['here@ go()', 'block(evaluate(expression=label:here@(call(name=#go()))))'],
    ['a += 1', 'block(evaluate(assign=+=(name=a literal=1)))'],
    [
      'run { (a, b) -> a }',
      'block(evaluate(call(name=#run() lambda(parameters(parameter(none ' +
        'expression=destructure(name=a name=b))) name=a))))',
    ],
  ])('converts %s', (statement, shape) => {
    expect(bodyOf(statement)).toBe(shape);
  });

  it('names enum entries, lambda properties and classes without a body', () => {
    const text = `
package p

import a.B
import c.*

val (left, right) = pair

class Empty

enum class Color {
    RED {
        fun paint() = 1
    };
}

val handler = { a: Int ->
    val x = a
    x
}

class C {
    var v = 0
        set(value) { field = value }

    fun vary(x: Int) = x
}
`;
    expect(unitsOf(text)).toEqual([
      'Color.RED.paint() function(none parameters block(return(literal=1)))',
      'handler function(none parameters(parameter(type=Int name=a)) block(declare=val(none ' +
        'name=x name=a) evaluate(name=x)))',
      'C.set v function(none parameters(parameter(none name=value)) ' +
        'block(evaluate(assign==(name=field name=value))))',
      'C.vary(Int) function(none parameters(parameter(type=Int name=x)) block(return(name=x)))',
    ]);
  });
});
