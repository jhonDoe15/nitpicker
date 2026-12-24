import { behaviourForSource } from '../../../dependency-versions/source/source-behaviour.mts';

type SharedMock = { readonly kind?: string | undefined; readonly isSpy: boolean };

export function keepsCalls(
  { kind, isSpy }: SharedMock,
  { filename, restoresAll }: { readonly filename: string; readonly restoresAll: boolean },
): boolean {
  if (restoresAll && (isSpy || kind === undefined)) {
    return false;
  }
  return (
    kind !== 'vitest' ||
    (behaviourForSource('vitest/keeps-mock-calls', filename) === 'holds' &&
      (!restoresAll || behaviourForSource('vitest/restore-all-keeps-calls', filename) === 'holds'))
  );
}
