import type { Diagnostic } from '../rust-types.mts';

function lintInTarget({ tool, rule, target }: Diagnostic): string {
  return JSON.stringify([tool, rule, target?.srcPath]);
}

export function projectDenials(
  diagnostics: readonly Diagnostic[],
): (diagnostic: Diagnostic) => boolean {
  const errors = diagnostics.filter(({ error }) => error);
  const named = new Set(errors.filter(({ level }) => level === 'lint').map(lintInTarget));
  const raised = new Set(errors.filter(({ level }) => level === 'warnings').map(lintInTarget));
  return (diagnostic) => {
    const lint = lintInTarget(diagnostic);
    const byName = diagnostic.level === 'lint' || named.has(lint) || !raised.has(lint);
    return diagnostic.error && diagnostic.level !== 'warnings' && byName;
  };
}
