import { behaviourForSource } from '../../../dependency-versions/source/source-behaviour.mts';

export function keepsCalls(
  runner: string | undefined,
  { filename, restoresAll }: { readonly filename: string; readonly restoresAll: boolean },
): boolean {
  return (
    runner !== 'vitest' ||
    (behaviourForSource('vitest/keeps-mock-calls', filename) === 'holds' &&
      (!restoresAll || behaviourForSource('vitest/restore-all-keeps-calls', filename) === 'holds'))
  );
}
