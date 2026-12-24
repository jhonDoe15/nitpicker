import { beforeAll, describe, expect, it } from 'vitest';
import { javaParser, type JvmParser } from '../test-support/parse-jvm.mts';
import { shownShape } from '../test-support/shape-views.mts';
import { present } from './nodes.mts';

const parsers: JvmParser[] = [];

beforeAll(async () => {
  parsers.push(await javaParser());
});

function unitsOf(text: string): string[] {
  return present(parsers[0])(text, 'A.java').map(({ name, tree }) => `${name} ${shownShape(tree)}`);
}

function bodyOf(statement: string): string {
  const [unit] = present(parsers[0])(`class A { void f() { ${statement} } }`, 'A.java');
  return shownShape(present(present(unit).tree.children[2]));
}

describe('the shapes of Java code', () => {
  it.each([
    ['++a;', 'block(evaluate(update=prefix++(name=a)))'],
    [
      'b = o instanceof Foo f;',
      'block(evaluate(assign==(name=b binary=instanceof(name=o expression=binding(type=Foo name=f)))))',
    ],
    [
      'try (r) { go(); }',
      'block(statement=try(evaluate(name=r) block(evaluate(call(name=#go())))))',
    ],
    ['for (;;) { go(); }', 'block(for(block none block block(evaluate(call(name=#go())))))'],
    ['if (a) int x = 1;', 'block(if(name=a block(declare(type=int name=x literal=1)) none))'],
    [
      'Runnable r = () -> { go(); };',
      'block(declare(type=Runnable name=r lambda(parameters block(evaluate(call(name=#go()))))))',
    ],
    [
      'use(new Runnable() { public void run() { go(); } });',
      'block(evaluate(call(name=#use() expression=anonymous:Runnable(expression=class_body:{ ' +
        'public void run() { go(); } }))))',
    ],
    [
      'b = o instanceof R(int x);',
      'block(evaluate(assign==(name=b binary=instanceof(name=o expression=pattern:R(int x)))))',
    ],
    [
      'try (R r = o()) { go(); }',
      'block(statement=try(declare(type=R name=r call(name=#o())) block(evaluate(call(name=#go())))))',
    ],
  ])('converts %s', (statement, shape) => {
    expect(bodyOf(statement)).toBe(shape);
  });

  it('names the members of anonymous classes and enum bodies', () => {
    const text = `
enum Color {
    RED;

    int tone;

    int tone() { return tone + RED.tone; }
}
class A {
    void f() {
        use(new Runnable() { public void run() { go(); } });
    }
}
`;
    expect(unitsOf(text)).toEqual([
      'Color.tone() function(type=int parameters block(return(binary=+(name=Color#tone ' +
        'member=tone(name=Color#RED)))))',
      'A.f() function(type=void parameters block(evaluate(call(name=#use() ' +
        'expression=anonymous:Runnable(expression=class_body:{ public void run() { go(); } })))))',
    ]);
  });

  it('names lambda fields and anonymous classes in field initializers', () => {
    const text = `class A {
    Runnable r = () -> { go(); };
    Object o = make(new Runnable() { public void run() {} });
}`;
    expect(unitsOf(text)).toEqual([
      'A.r function(none parameters block(evaluate(call(name=#go()))))',
      'A.new Runnable.run() function(type=void parameters block)',
    ]);
  });
});
