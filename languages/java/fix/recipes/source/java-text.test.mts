import { describe, expect, it } from 'vitest';
import { depthsOf, maskedOf, methodsOf, typeBlocksOf } from './java-text.mts';

function typesIn(code: string): string[] {
  return typeBlocksOf(code, depthsOf(code)).map(({ kind, name }) => `${kind} ${name}`);
}

describe('maskedOf', () => {
  it.each([
    ['a string', 'a "bc" d', 'a "  " d'],
    ['a string that never closes', 'a "bc\nd', 'a "  \nd'],
    ['a lone quote', '"', '"'],
    ['a text block', '"""\nab\n""" x', '"""\n  \n""" x'],
    ['a text block that never closes', '"""\nab', '"""\n  '],
    ['a comment that never closes', 'a /* b', 'a     '],
  ])('blanks %s without moving the code around it', (_case, text, code) => {
    expect(maskedOf(text).code).toBe(code);
  });
});

describe('typeBlocksOf', () => {
  it('lists only the outermost types that have a whole body', () => {
    expect(typesIn('record R() {}\nclass A { class B {} }\n')).toEqual(['record R', 'class A']);
    expect(typesIn('class A {')).toEqual([]);
    expect(typesIn('class A;')).toEqual([]);
  });
});

describe('methodsOf', () => {
  it('reads the parts of a declaration and leaves out creations and unclosed bodies', () => {
    const code = 'class A {\n  void run() {}\n  Object o = new Object() {};\n  void open() {';
    const methods = methodsOf(code, depthsOf(code));

    expect(methods.map(({ name, throws, depth }) => ({ name, throws, depth }))).toEqual([
      { name: 'run', throws: '', depth: 1 },
    ]);
  });
});
