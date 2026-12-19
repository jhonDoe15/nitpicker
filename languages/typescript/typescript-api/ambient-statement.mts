import type TypeScript from 'typescript';

export function isAmbientStatement(
  ts: typeof TypeScript,
  statement: TypeScript.Statement,
): boolean {
  if (ts.isNamespaceExportDeclaration(statement)) {
    return true;
  }
  return (
    ts.isModuleDeclaration(statement) &&
    (ts.isStringLiteral(statement.name) ||
      (statement.flags & ts.NodeFlags.GlobalAugmentation) !== 0)
  );
}
