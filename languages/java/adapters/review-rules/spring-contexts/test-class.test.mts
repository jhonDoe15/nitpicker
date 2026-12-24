import { describe, expect, it } from 'vitest';
import { testClassOf } from './test-class.mts';

describe('reading a test class', () => {
  it('reads a class in the default package and drops empty annotation parentheses', () => {
    const found = testClassOf(
      '@SpringBootTest()\nclass OrderTest {\n  @Test\n  void works() {}\n}\n',
    );
    expect(found).toEqual({
      name: 'OrderTest',
      parent: undefined,
      packageName: '',
      line: 2,
      abstract: false,
      tests: true,
      annotations: ['@SpringBootTest'],
      mocks: [],
      ownContext: false,
    });
  });

  it.each([
    ['an interface', 'interface OrderTest {}'],
    ['a class without a body', 'class OrderTest'],
    ['a file without a type', 'package shop;'],
  ])('has no test class for %s', (_, text) => {
    expect(testClassOf(text)).toBe(undefined);
  });

  it('still reads the members of a class whose closing brace is missing', () => {
    const found = testClassOf('class OrderTest {\n  @MockBean Client client;\n  @Test void a() {}');
    expect(found).toEqual({
      name: 'OrderTest',
      parent: undefined,
      packageName: '',
      line: 1,
      abstract: false,
      tests: true,
      annotations: [],
      mocks: ['@MockBean Client'],
      ownContext: false,
    });
  });

  it('names a mock bean field whose declaration is cut off with an empty type', () => {
    const found = testClassOf('class OrderTest {\n  @MockBean Client client\n}');
    expect(found?.mocks).toEqual(['@MockBean ']);
  });
});
