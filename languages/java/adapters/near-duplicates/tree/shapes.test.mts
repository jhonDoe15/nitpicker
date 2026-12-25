import { describe, expect, it } from 'vitest';
import type { Node } from 'web-tree-sitter';
import type { Language } from '../jvm-types.mts';
import { javaShapes, jvmGrammars } from '../test-support/parse-jvm.mts';
import { shownShape } from '../test-support/shape-views.mts';
import { at, present } from './nodes.mts';
import { languageUnits } from './unit-driver.mts';

const { unitsOf, bodyOf } = await javaShapes();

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
    [
      'java.util.Objects.hash(a);',
      'block(evaluate(call(member=hash(name=java.util.Objects) name=a)))',
    ],
    [
      'Shop shop = s(); shop.part.Size.go();',
      'block(declare(type=Shop name=shop call(name=#s())) ' +
        'evaluate(call(member=go(member=Size(member=part(name=shop))))))',
    ],
    ['a.Size.go();', 'block(evaluate(call(member=go(member=Size(name=a)))))'],
    ['this.shop.Size.go();', 'block(evaluate(call(member=go(member=Size(member=shop(this))))))'],
    [
      'super.shop.Size.go();',
      'block(evaluate(call(member=go(member=Size(member=shop(name=super))))))',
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

describe('the unit driver', () => {
  it('reads the list a converter returns as one block', async () => {
    const declaration = (program: Node) =>
      present(program.descendantsOfType('local_variable_declaration')[0]);
    const language: Language = {
      converters: {
        local_variable_declaration: (source) => [at('first', source), at('second', source)],
      },
      context: {},
      isStatementNode: () => true,
      fileScope: () => ({ imported: new Map(), packageName: '', stars: [], classes: [] }),
      outerScope: () => ({ fields: new Map(), methods: new Map(), unstable: new Set() }),
      boundNames: () => new Set(),
      isUnit: (node) => node.type === 'method_declaration',
      isFinal: () => true,
      unitLabel: () => 'f',
      scopeOf: (_, entry) => entry,
      functionOf: (node, context) => at('function', node, [context.get(declaration(node))]),
    };
    const { parser } = (await jvmGrammars()).java;
    const program = present(parser.parse('class A { void f() { int a; } }')).rootNode;

    expect(languageUnits(language, program, 'A.java').map(({ tree }) => shownShape(tree))).toEqual([
      'function(block(first second))',
    ]);
  });
});
