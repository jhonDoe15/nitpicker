import { expect, it } from 'vitest';
import { isOwnMember, type MemberFacts } from './library-members.mts';

function member(fileNames: readonly string[] | undefined): MemberFacts {
  const declarations = fileNames?.map((fileName) => ({
    getSourceFile: () => ({ fileName, isDeclarationFile: fileName.endsWith('.d.ts') }),
  }));
  return { declarations };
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
