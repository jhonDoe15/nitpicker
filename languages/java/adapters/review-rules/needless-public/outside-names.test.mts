import { describe, expect, it, vi } from 'vitest';
import type { TypeName } from '../whole-build/public-declarations.mts';
import { namedOutside } from './outside-names.mts';

function typesOf(count: number): Map<string, TypeName> {
  return new Map(
    Array.from({ length: count }, (_, at): [string, TypeName] => {
      const simpleName = `Type${String(at)}`;
      const className = `shop.${simpleName}`;
      return [className, { className, packageName: 'shop', simpleName }];
    }),
  );
}

function textsOf(count: number) {
  return Array.from({ length: count }, (_, at) => {
    const text = `package app;\n\nclass User${String(at)} {\n  String name = "shop.Type${String(at)}";\n}\n`;
    return { file: `User${String(at)}.java`, code: text, named: text };
  });
}

describe('the classes other packages name', () => {
  it('goes through every class a fixed number of times, however many files there are', () => {
    const passes = [1, 50].map((files) => {
      const types = typesOf(50);
      const values = vi.spyOn(types, 'values');
      expect(namedOutside(textsOf(files), types).size).toBe(files);
      return values.mock.calls.length;
    });

    expect(passes[1]).toBe(passes[0]);
  });
});
