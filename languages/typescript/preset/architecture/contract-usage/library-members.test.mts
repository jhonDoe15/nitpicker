import type TypeScript from 'typescript';
import { expect, it } from 'vitest';
import { isOwnMember } from './library-members.mts';

function member(fileNames: readonly string[] | undefined): TypeScript.Symbol {
  const declarations = fileNames?.map((fileName) => ({
    getSourceFile: () => ({ fileName, isDeclarationFile: fileName.endsWith('.d.ts') }),
  }));
  return { declarations } as unknown as TypeScript.Symbol;
}

it.each([
  ['a symbol without declarations', undefined, true],
  ['a symbol with an empty declaration list', [], true],
  ['a dependency declaration', ['/p/node_modules/x/index.d.ts'], false],
  ['a default library declaration', ['/ts/lib.es2020.d.ts'], false],
  ['a project declaration file', ['/p/src/types.d.ts'], true],
  ['a mix of library and project declarations', ['/ts/lib.dom.d.ts', '/p/src/a.d.ts'], true],
])('classifies %s', (_name, fileNames, own) => {
  expect(isOwnMember(member(fileNames))).toBe(own);
});
