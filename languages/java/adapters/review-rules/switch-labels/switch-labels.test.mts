import { describe, expect, it } from 'vitest';
import { declaredTypes, listedLabels, switchBody } from './switch-labels.mts';

describe('switch labels', () => {
  it('reads the body between the braces of a switch', () => {
    expect(switchBody('switch (x) { case A -> { a(); } } rest', 0)).toBe(' case A -> { a(); } ');
  });

  it.each([
    ['there is no opening brace', 'switch (x)'],
    ['the braces never close', 'switch (x) { case A:'],
  ])('has no body when %s', (_, text) => {
    expect(switchBody(text, 0)).toBe('');
  });

  it('lists the labels and leaves out the ones that share the default branch', () => {
    expect(listedLabels('case A, B -> x(); case null -> n(); case C: default: y();')).toEqual([
      ['A'],
      ['B'],
    ]);
  });

  it('knows the one declared type of a subject', () => {
    expect(declaredTypes('void f(Color color) {}', 'color')).toEqual(['Color']);
    expect(declaredTypes('Color color; Shade color;', 'color')).toBe(undefined);
    expect(declaredTypes('Color color;', 'this.color')).toBe(undefined);
  });
});
