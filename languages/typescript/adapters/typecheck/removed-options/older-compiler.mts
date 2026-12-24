import type TypeScript from 'typescript';

const UNKNOWN_OPTION = 5023;
const ADDED_BY_NITPICKER = ['isolatedDeclarations', 'noCheck', 'noUncheckedSideEffectImports'];

export function knownToCompiler(
  ts: typeof TypeScript,
  errors: readonly TypeScript.Diagnostic[],
): TypeScript.Diagnostic[] {
  return errors.filter((error) => {
    if (error.code !== UNKNOWN_OPTION) {
      return true;
    }
    const message = ts.flattenDiagnosticMessageText(error.messageText, '\n');
    return !ADDED_BY_NITPICKER.some((option) => message.includes(`'${option}'`));
  });
}
