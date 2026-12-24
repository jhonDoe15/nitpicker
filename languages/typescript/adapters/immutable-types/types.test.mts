import { describe, expect, it } from 'vitest';
import { typescriptApi } from '../typed/typescript-program.mts';
import { kindOfType, mutablePart } from './types.mts';

const ts = typescriptApi();

function typeOfValue(code: string) {
  const sourceFile = ts.createSourceFile('a.ts', code, ts.ScriptTarget.Latest, true);
  const [first] = sourceFile.statements.filter(ts.isVariableStatement);
  const type = first?.declarationList.declarations[0]?.type;
  if (type === undefined) {
    throw new Error(`No typed variable in ${code}`);
  }
  return { type, sourceFile };
}

function flagged(code: string): string | undefined {
  const { type, sourceFile } = typeOfValue(code);
  return mutablePart(type, sourceFile)?.typeNode.getText(sourceFile);
}

describe('the mutable part of a type', () => {
  it.each([
    ['declare const v: A | { readonly a: string[] };', 'string[]'],
    ['declare const v: Readonly<{ readonly a: Set<string> }>;', 'Set<string>'],
    ['declare const v: Readonly;', undefined],
    ['declare const v: Readonly<Date>;', undefined],
    ['declare const v: readonly [string, number[]];', undefined],
    ['declare const v: keyof Missing;', undefined],
    ['type B = C; type C = D; type D = E; type E = F[]; declare const v: B;', 'F[]'],
    [
      'type B = C; type C = D; type D = E; type E = F; type F = G[]; declare const v: B;',
      undefined,
    ],
  ])('reads %s', (code, expected) => {
    expect(flagged(code)).toBe(expected);
  });

  it('gives no kind to a type it does not know', () => {
    const { type, sourceFile } = typeOfValue('declare const v: Missing;');

    expect(kindOfType(type, sourceFile)).toEqual({});
  });
});
