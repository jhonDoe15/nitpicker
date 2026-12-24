import { describe, expect, it } from 'vitest';
import { tokenizeJvm } from '../../reuse/source/tokens/jvm-tokens.mts';
import { testBodies } from './test-bodies.mts';

function bodies(text: string, kotlin = false) {
  return testBodies(tokenizeJvm(text, { kotlin }), { kotlin });
}

const names = (text: string, kotlin = false) => bodies(text, kotlin).map(({ name }) => name);
const shapes = (text: string, kotlin = false) => bodies(text, kotlin).map(({ shape }) => shape);

describe('test methods', () => {
  it('are found under a fully qualified annotation', () => {
    expect(names('class A { @org.junit.jupiter.api.Test void a() { f(); } }')).toEqual(['a']);
  });

  it('keep their other annotations in the shape, but not their display names', () => {
    expect(shapes('@DisplayName("x") @Test @Tag("slow") void a() { f(1); }')).toEqual([
      '@ Test @ Tag ( <lit> ) | f ( <lit> ) ;',
    ]);
  });

  it('are not fields or methods without a body', () => {
    expect(names('class A { @Test public int count; }')).toEqual([]);
    expect(names('abstract class A { @Test abstract void a(); }')).toEqual([]);
  });
});

describe('an unfinished file', () => {
  it('has no test for an annotation or a parameter list that nothing follows', () => {
    expect(names('@Test')).toEqual([]);
    expect(names('@Test void a(')).toEqual([]);
  });

  it('gives a test with an unclosed body an empty body', () => {
    expect(shapes('class A { @Test void a() { f();')).toEqual(['@ Test | ']);
    expect(shapes('test("adds") { f()', true)).toEqual([' | ']);
  });

  it('gives an expression body that ends the file all that is left of it', () => {
    expect(shapes('@Test fun a() = f(1)', true)).toEqual(['@ Test | f ( <lit> )']);
    expect(shapes('@Test fun a() =', true)).toEqual(['@ Test | ']);
  });

  it('places a test in no block when the class is not closed', () => {
    expect(bodies('class A { @Test void a() { }').map(({ parent }) => parent)).toEqual([-1]);
  });
});

describe('Kotest declarations', () => {
  it('start their own line or statement', () => {
    expect(names('val x = test("no") { }', true)).toEqual([]);
    expect(names('setUp()\ntest("yes") { }', true)).toEqual(['yes']);
    expect(names('class A : StringSpec({ "adds" { f() } })', true)).toEqual(['adds']);
  });
});
