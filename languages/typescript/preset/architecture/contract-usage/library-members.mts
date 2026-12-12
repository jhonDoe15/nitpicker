import type TypeScript from 'typescript';

const DEPENDENCY = /[\\/]node_modules[\\/]/u;
const DEFAULT_LIBRARY = /(?:^|[\\/])lib\.[\w.]*\.d\.ts$/u;

function isLibraryFile(source: TypeScript.SourceFile): boolean {
  return (
    source.isDeclarationFile &&
    (DEPENDENCY.test(source.fileName) || DEFAULT_LIBRARY.test(source.fileName))
  );
}

export function isOwnMember(member: TypeScript.Symbol): boolean {
  const declarations = member.declarations ?? [];
  return (
    declarations.length === 0 ||
    !declarations.every((declaration) => isLibraryFile(declaration.getSourceFile()))
  );
}
