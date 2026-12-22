import type TypeScript from 'typescript';

export function initializerOf(
  ts: typeof TypeScript,
  code: string,
): TypeScript.Expression | undefined {
  const file = ts.createSourceFile('x.ts', `const value = ${code};`, ts.ScriptTarget.Latest, true);
  const [statement] = file.statements;
  if (statement === undefined || !ts.isVariableStatement(statement)) {
    return undefined;
  }
  return statement.declarationList.declarations[0]?.initializer;
}
