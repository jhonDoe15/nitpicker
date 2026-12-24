import { describe, expect, it } from 'vitest';
import { javaOutline } from './members.mts';

describe('javaOutline on an enum', () => {
  it('adds no empty constant after a trailing comma', () => {
    const { members } = javaOutline('enum Color {\n  RED,\n  GREEN,\n}\n');

    expect(members.map(({ kind, start, end }) => [kind, start, end])).toEqual([
      ['header', 1, 1],
      ['constant', 2, 2],
      ['constant', 3, 3],
    ]);
  });
});

describe('javaOutline on a module declaration', () => {
  it('finds no type and no member in module-info.java', () => {
    const { members, types } = javaOutline('module shop {\n  requires java.sql;\n}\n');

    expect({ members, types }).toEqual({ members: [], types: [] });
  });
});
