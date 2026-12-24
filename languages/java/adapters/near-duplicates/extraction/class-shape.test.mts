import { describe, expect, it } from 'vitest';
import { classProblem, enclosingClass, instanceStateOf } from '../extract/class-shape.mts';
import { present } from '../tree/nodes.mts';
import { javaParsing, nodesOf } from '../test-support/in-process/java-nodes.mts';

const { parseJava } = await javaParsing();

const SCOPE = 'an anonymous class sits in a generic method or next to a local type';

function methodsNamed(text: string, name: string) {
  const root = parseJava(text);
  return nodesOf(root, 'method_declaration').filter(
    (method) => method.childForFieldName('name')?.text === name,
  );
}

function anonymous(member: string, extra = ''): string {
  return `new Object() { ${extra}int ${member}() { return 1; } }`;
}

function twins(extra = ''): string {
  return `Object a = ${anonymous('get', extra)}; Object b = ${anonymous('get')};`;
}

describe('the classes of two copies in anonymous classes', () => {
  it.each([
    ['a plain method', `class C { void run() { ${twins()} } }`, undefined],
    ['a generic method', `class C { <T> void run() { ${twins()} } }`, SCOPE],
    ['a method with a local type', `class C { void run() { class Local {} ${twins()} } }`, SCOPE],
    ['a field initialiser', `class C { ${twins()} }`, undefined],
    [
      'an anonymous class with a field',
      `class C { void run() { ${twins('int x; ')} } }`,
      'an anonymous class declares more than methods',
    ],
    [
      'two classes',
      `class C { Object a = ${anonymous('get')}; } class D { Object b = ${anonymous('get')}; }`,
      'the copies are not in one class',
    ],
  ])('judges %s', (_name, text, problem) => {
    expect(classProblem(methodsNamed(text, 'get'), true)).toBe(problem);
  });

  it.each([
    [
      'inside another anonymous class',
      `class C { Object o = new Object() { Object p = ${anonymous('get')}; }; }`,
    ],
    ['outside any class', `Object a = ${anonymous('get')};`],
  ])('names no enclosing class for one %s', (_name, text) => {
    const [method] = methodsNamed(text, 'get');

    expect(enclosingClass(present(method))).toBe(undefined);
  });
});

const HOLDER = [
  'int count; static int LIMIT; static void helper() {} void touch() {}',
  'class Inner {}',
].join(' ');

function stateIn(body: string, header = 'class C'): string {
  const root = parseJava(`${header} { ${HOLDER} void run(int n) { ${body} } }`);
  return instanceStateOf(present(nodesOf(root, 'method_declaration').at(-1)), []);
}

describe('the state of its class a method reads', () => {
  it.each([
    ['only its parameter', 'int m = n + 1;', 'none'],
    ['a static field', 'int m = LIMIT;', 'none'],
    ['an instance field', 'int m = count;', 'instance'],
    ['a name it cannot see declared', 'int m = other;', 'instance'],
    ['a capitalised type name', 'Math.abs(n);', 'none'],
    ['a member of another object', 'int m = other.length;', 'instance'],
    ['this', 'Object m = this;', 'instance'],
    ['super', 'super.hashCode();', 'instance'],
    ['a static method of the class', 'helper();', 'none'],
    ['an instance method of the class', 'touch();', 'instance'],
    ['a method it does not declare', 'missing();', 'instance'],
    ['a method of another object', 'Math.abs(LIMIT);', 'none'],
    ['an inner class', 'Object m = new Inner();', 'instance'],
    ['another class', 'Object m = new StringBuilder();', 'none'],
  ])('is read from %s', (_name, body, state) => {
    expect(stateIn(body)).toBe(state);
  });

  it.each([
    ['a constant a supertype may declare', 'int m = OTHER;', 'ambiguous'],
    ['a static method beside a supertype', 'helper();', 'ambiguous'],
  ])('cannot tell %s', (_name, body, state) => {
    expect(stateIn(body, 'class C extends Base')).toBe(state);
  });
});
