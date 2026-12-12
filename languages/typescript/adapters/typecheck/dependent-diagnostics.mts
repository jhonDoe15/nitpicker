import type TypeScript from 'typescript';

const UNRESOLVED_MODULE_CODES = new Set([2307, 2305, 2792, 7016]);

const UNRESOLVED_IMPORT_FOLLOW_ONS = new Set([7006, 7031, 2578, 18046]);

const EMIT_LAYOUT_CODES = new Set([6059]);

const UNNAMEABLE_DECLARATION_TYPES = new Set([
  2742, 2883, 4023, 4026, 4029, 4038, 4041, 4050, 4053, 4058, 4061, 4068, 4071, 4076, 4095, 4098,
  4108,
]);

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
      !UNNAMEABLE_DECLARATION_TYPES.has(code) &&
      !EMIT_LAYOUT_CODES.has(code) &&
      (file === undefined ||
        !(UNRESOLVED_IMPORT_FOLLOW_ONS.has(code) && unresolved.has(file.fileName))),
  );
}
