import type TypeScript from 'typescript';

const UNRESOLVED_MODULE_CODES = new Set([2307, 2305, 2792, 7016]);

const UNRESOLVED_IMPORT_FOLLOW_ONS = new Set([7006, 7031, 2578, 18046]);

function filesWithUnresolvedImports(diagnostics: readonly TypeScript.Diagnostic[]): Set<string> {
  return new Set(
    diagnostics.flatMap(({ code, file }) =>
      file !== undefined && UNRESOLVED_MODULE_CODES.has(code) ? [file.fileName] : [],
    ),
  );
}

export function withoutDependentDiagnostics(
  diagnostics: readonly TypeScript.Diagnostic[],
): TypeScript.Diagnostic[] {
  const unresolved = filesWithUnresolvedImports(diagnostics);
  return diagnostics.filter(
    ({ code, file }) =>
      file === undefined ||
      !(UNRESOLVED_IMPORT_FOLLOW_ONS.has(code) && unresolved.has(file.fileName)),
  );
}
