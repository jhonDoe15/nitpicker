import type TypeScript from 'typescript';

function isDiagnostics(value: unknown): value is readonly TypeScript.Diagnostic[] {
  return Array.isArray(value);
}

export function parseDiagnosticsOf(
  sourceFile: TypeScript.SourceFile,
): readonly TypeScript.Diagnostic[] {
  const found: unknown = Reflect.get(sourceFile, 'parseDiagnostics');
  return isDiagnostics(found) ? found : [];
}
