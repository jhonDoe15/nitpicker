import { machineMemory } from '../../../../../shared/processes/machine-capacity.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';

const COLLECTOR = 'GOGC';
const MEMORY_LIMIT = 'GOMEMLIMIT';
const LIMIT_SHARE = 0.75;
const MIB = 1024 ** 2;

/**
 * Turns Go's garbage collector off for one tsgolint process. It builds one program, checks it and exits, and nearly
 * all it allocates stays in use until then, so collecting costs CPU time and frees little. The collector only
 * starts again when the process nears most of the machine's memory. A setting of the user's own stays as it is.
 */
export function collectorSettings(
  environment: Environment,
  memory = machineMemory(),
): Readonly<Record<string, string>> {
  if (environment[COLLECTOR] !== undefined || environment[MEMORY_LIMIT] !== undefined) {
    return {};
  }
  const megabytes = Math.floor((memory * LIMIT_SHARE) / MIB);
  return { [COLLECTOR]: 'off', [MEMORY_LIMIT]: `${String(megabytes)}MiB` };
}
