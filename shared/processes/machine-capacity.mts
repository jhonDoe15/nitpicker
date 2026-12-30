import { availableParallelism, totalmem } from 'node:os';

/** The cores of one package's checks while other packages of the run are checked beside it. */
export const CORES_PER_PROJECT = 4;
const PROJECT_CORES_VARIABLE = 'NITPICKER_PROJECT_CORES';

export const PROJECT_CORES_ENVIRONMENT: Readonly<Record<string, string>> = {
  [PROJECT_CORES_VARIABLE]: String(CORES_PER_PROJECT),
};

export function machineMemory(
  constrained: number = process.constrainedMemory(),
  total: number = totalmem(),
): number {
  return constrained > 0 && constrained < total ? constrained : total;
}

/**
 * How many checks run at once, and how many compilers one of them opens: every core the run may use, unless
 * `NITPICKER_MAX_PARALLEL` says otherwise. What fits in memory is decided where the memory is handed out.
 */
export function resolveMaxParallel(
  environment: Readonly<Record<string, string | undefined>>,
  available: number = availableParallelism(),
): number {
  const configured = environment['NITPICKER_MAX_PARALLEL'];
  if (configured === undefined) {
    const share = Number(environment[PROJECT_CORES_VARIABLE] ?? available);
    return Math.max(1, Math.min(share, available));
  }
  const value = Number(configured);
  if (!Number.isInteger(value) || value < 1) {
    throw new TypeError(`NITPICKER_MAX_PARALLEL must be a positive integer, not "${configured}"`);
  }
  return value;
}
