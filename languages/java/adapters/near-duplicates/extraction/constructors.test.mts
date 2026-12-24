import { describe, expect, it } from 'vitest';
import {
  isSingleConstructor,
  readerFor,
  thrownBy,
} from '../extract/creation/exceptions/constructors.mts';
import { javaParsing, nodeOf } from '../test-support/in-process/java-nodes.mts';
import type { TypeSources } from '../extract-types.mts';

const { parseJava, parseTree } = await javaParsing();

const NOWHERE = '/nonexistent';
const MAKE = 'class Make';
const NEW_KIT = 'new Kit(1)';
const NEW_WRAP = 'new Wrap()';

function typesOf(files: Readonly<Record<string, string>>): TypeSources {
  const sources = Object.entries(files).map(([file, text]) => ({
    file,
    text,
    rootNode: parseJava(text),
  }));
  return readerFor(NOWHERE, sources, parseTree);
}

const LIBRARY = typesOf({
  'demo/Wrap.java':
    'package demo;\nclass Wrap { Wrap(Exception e) throws java.io.IOException {} Wrap() {} }',
  'demo/Open.java': 'package demo;\nclass Open { Open(Object... all) {} }',
  'demo/Empty.java': 'package demo;\nclass Other {}',
  'demo/Base.java': 'package demo;\nclass Base { static class Inner {} }',
  'demo/Deep.java': 'package demo;\nclass Deep extends Far {}',
  'demo/Hollow.java': 'package demo;\nclass Unrelated {}',
  'lib/Kit.java': 'package lib;\nclass Kit { Kit(int size) {} }',
});

function answers(text: string, types: TypeSources = LIBRARY) {
  const creation = nodeOf(parseJava(text), 'object_creation_expression');
  return [isSingleConstructor(creation, types), thrownBy(creation, types)];
}

function make(expression: string, header = MAKE, imports = '', pack = 'package demo;\n') {
  return `${pack}${imports}${header} { void run() { Object made = ${expression}; } }`;
}

const UNSURE = [false, undefined];
const SINGLE = [true, []];

describe('the constructors a creation resolves to', () => {
  it.each([
    ['a class of the same package', make(NEW_WRAP), [true, []]],
    ['the constructor that throws', make('new Wrap(e)'), [true, ['java.io.IOException']]],
    ['a varargs constructor', make('new Open()'), UNSURE],
    ['a file that does not declare the class', make('new Empty()'), UNSURE],
    ['a scoped class of the project', make('new lib.Kit(1)'), SINGLE],
    ['a scoped class of the JDK', make('new java.lang.StringBuilder()'), [false, []]],
    ['a nested name that is not a package', make('new Outer.Inner()'), UNSURE],
    ['a generic type', make('new java.util.ArrayList<String>()'), UNSURE],
    ['a parameterised simple type', make('new Wrap<String>()'), UNSURE],
    ['an anonymous class', make('new Wrap() {}'), UNSURE],
    ['an imported class', make(NEW_KIT, MAKE, 'import lib.Kit;\n'), SINGLE],
    ['an import on demand', make(NEW_KIT, MAKE, 'import lib.*;\n'), UNSURE],
    ['a static import', make(NEW_KIT, MAKE, 'import static lib.A.Kit;\n'), UNSURE],
    ['a source without a package', make('new Nothing()', MAKE, '', ''), UNSURE],
  ])('%s', (_name, text, expected) => {
    expect(answers(text)).toEqual(expected);
  });

  it.each([
    ['a JDK class that is safe to call', 'new RuntimeException()', true],
    ['a JDK class that is not listed', 'new Thread()', false],
  ])('%s', (_name, expression, single) => {
    const creation = nodeOf(parseJava(make(expression)), 'object_creation_expression');

    expect(isSingleConstructor(creation)).toBe(single);
  });

  it.each([
    ['a member of the enclosing class', 'class Make { static class Wrap {} ', SINGLE],
    ['a member of a superclass in the file', 'class Make extends Top { ', SINGLE],
    ['a member of a superclass of the package', 'class Make extends Base { ', SINGLE],
    ['a superclass whose own supertype is unknown', 'class Make extends Deep { ', UNSURE],
    ['a superclass the package file lacks', 'class Make extends Hollow { ', UNSURE],
    ['a superclass nobody declares', 'class Make extends Gone<String> { ', UNSURE],
    ['a qualified superclass', 'class Make extends a.Gone { ', UNSURE],
    ['a superclass in the file without the member', 'class Make extends Plain { ', UNSURE],
    ['a superclass with its own parent', 'class Make extends Child { ', UNSURE],
    ['a record', 'record Make(int a) { ', UNSURE],
  ])('looks in %s', (_name, header, expected) => {
    const rest = [
      'class Top { static class Wrap {} }',
      'class Plain {}',
      'class Child extends Far {}',
    ].join('\n');
    const text = `package demo;\n${header}void run() { Object made = new Wrap(); } }\n${rest}`;
    const types = typesOf({
      'demo/Base.java': 'package demo;\nclass Base { static class Wrap {} }',
      'demo/Deep.java': 'package demo;\nclass Deep extends Far {}',
      'demo/Hollow.java': 'package demo;\nclass Unrelated {}',
    });

    expect(answers(text, types)).toEqual(expected);
  });

  it('finds a superclass by its single import', () => {
    const text = make(NEW_WRAP, 'class Make extends Base', 'import lib.Base;\n', '');
    const types = typesOf({
      'lib/Base.java': 'package lib;\nclass Base { static class Wrap {} }',
    });

    expect(answers(text, types)).toEqual(SINGLE);
  });

  it('cannot place a superclass in the default package', () => {
    const text = make(NEW_WRAP, 'class Make extends Base', '', '');

    expect(answers(text)).toEqual(UNSURE);
  });

  it('looks up a top-level name without a package by its own name', () => {
    const types = typesOf({ 'Lone.java': 'class Lone {}' });

    expect(types.open('Lone')?.rootNode.text).toBe('class Lone {}');
    expect(types.open('Lost')).toBe(undefined);
  });
});
