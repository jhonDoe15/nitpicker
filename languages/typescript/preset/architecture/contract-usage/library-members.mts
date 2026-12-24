import { DEPENDENCY_SEGMENT } from '../../../adapters/test-runners/node-test/node-patterns.cjs';

type SourceFileFacts = { readonly fileName: string; readonly isDeclarationFile: boolean };

export type MemberFacts = {
  readonly declarations?: readonly { getSourceFile(): SourceFileFacts }[] | undefined;
};

const DEFAULT_LIBRARY = /(?:^|[\\/])lib\.[\w.]*\.d\.ts$/u;

function isLibraryFile(source: SourceFileFacts): boolean {
  return (
    source.isDeclarationFile &&
    (DEPENDENCY_SEGMENT.test(source.fileName) || DEFAULT_LIBRARY.test(source.fileName))
  );
}

export function isOwnMember(member: MemberFacts): boolean {
  const declarations = member.declarations ?? [];
  return (
    declarations.length === 0 ||
    !declarations.every((declaration) => isLibraryFile(declaration.getSourceFile()))
  );
}
