import { describe, expect, it } from 'vitest';
import { javaResolver, typeDeclarations } from './java-declarations.mts';

describe('typeDeclarations', () => {
  it('gives a header without a body no members, so later types are not nested in it', () => {
    const types = typeDeclarations(
      'boolean same = record instanceof Parcel; class Parcel {}',
      'shop',
    );

    expect(types.map((type) => type.qualified)).toEqual(['shop.instanceof', 'shop.Parcel']);
    expect(types[0]?.close).toBe(-1);
  });

  it('runs an unclosed body to the end of the file', () => {
    const text = 'class Outer { class Inner {}';

    expect(typeDeclarations(text, '').map(({ qualified, close }) => [qualified, close])).toEqual([
      ['Outer', text.length],
      ['Outer$Inner', text.length - 1],
    ]);
  });
});

describe('javaResolver', () => {
  it('resolves imports, local types and the default package', () => {
    const resolve = javaResolver('import shop.lower.name;\n', '', [
      {
        qualified: 'Local',
        name: 'Local',
        annotation: true,
        index: 0,
        open: -1,
        close: -1,
        annotations: [],
      },
    ]);

    expect([resolve('name'), resolve('Local.Nested'), resolve('Other')]).toEqual([
      ['shop.lower.name'],
      ['Local$Nested'],
      ['Other'],
    ]);
  });
});
