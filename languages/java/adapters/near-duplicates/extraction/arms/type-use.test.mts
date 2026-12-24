import { describe, expect, it } from 'vitest';
import { typeUseProblem } from '../../extract/holes/type-use.mts';
import { javaParsing, nodeOf, nodesOf } from '../../test-support/in-process/java-nodes.mts';

const { parseJava } = await javaParsing();

const CONTEXT = 'a differing type is used where a type parameter cannot stand for it';
const VALUES = 'the code uses a value of the differing type in a way a type parameter cannot cover';

function problemOf(member: string): string | undefined {
  const method = nodeOf(parseJava(`class C { ${member} }`), 'method_declaration');
  const holes = nodesOf(method, 'type_identifier', 'Time').map((node) => ({
    occurrences: [{ a: node, b: node }],
  }));
  return typeUseProblem(method, holes);
}

describe('where a differing type is written', () => {
  it.each([
    ['as a parameter', 'void f(Time at) {}'],
    ['as a return type', 'Time f() { return null; }'],
    ['as an array parameter', 'void f(Time[] all) {}'],
    ['as a type argument', 'void f(List<Time> all) {}'],
    ['as a type argument of a call', 'void f() { this.<Time>g(); }'],
    ['nowhere', 'void f() {}'],
  ])('can be a type parameter %s', (_name, member) => {
    expect(problemOf(member)).toBe(undefined);
  });

  it.each([
    ['to create an object', 'void f() { Object o = new Time(); }'],
    ['in a class literal', 'void f() { Object o = Time.class; }'],
    ['in a generic class literal', 'void f() { Object o = List<Time>.class; }'],
  ])('cannot be a type parameter %s', (_name, member) => {
    expect(problemOf(member)).toBe(CONTEXT);
  });
});

function onList(body: string): string | undefined {
  return problemOf(`Object f(List<Time> all, Object o) { ${body} return null; }`);
}

describe('the values of a differing type', () => {
  it.each([
    ['is counted', 'all.size();'],
    ['grows', 'all.add(null);'],
    ['is changed as a statement', 'all.set(0, null);'],
    ['is read into a variable', 'Object first = all.get(0);'],
    ['is read into an inferred local that is only copied', 'var first = all.get(0); o = first;'],
    ['is walked', 'for (Object item : all) {}'],
    ['is compared with null', 'if (all == null) {}'],
    ['is added to itself', 'all.add(all);'],
    ['is returned', 'return all;'],
    ['has nothing to do with an inferred local', 'var one = 1;'],
  ])('may be used when the list %s', (_name, body) => {
    expect(onList(body)).toBe(undefined);
  });

  it.each([
    ['is passed on', 'use(all);'],
    ['is passed to a constructor', 'o = new ArrayList<>(all);'],
    ['is passed to another object', 'o.add(all);'],
    ['gives its old value away', 'use(all.set(0, null));'],
    ['gives an element away', 'use(all.get(0));'],
    ['is sorted', 'all.sort(null);'],
    ['is joined to a text', 'o = all + "";'],
    ['feeds an inferred local that is called', 'var first = all.get(0); first.toString();'],
  ])('may not be used when the list %s', (_name, body) => {
    expect(onList(body)).toBe(VALUES);
  });

  it.each([
    ['a single value', 'void f(Time at) { at.toString(); }'],
    ['an array', 'void f(Time[] all) { all.clone(); }'],
    ['a looped value', 'void f() { for (Time at : times()) { at.getTime(); } }'],
    ['a local', 'void f() { Time at = null; at.getTime(); }'],
  ])('may not call a method of %s', (_name, member) => {
    expect(problemOf(member)).toBe(VALUES);
  });
});
