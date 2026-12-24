import { machineMemory } from '../../../../../shared/processes/machine-capacity.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';

const COLLECTOR = 'GOGC';
const MEMORY_LIMIT = 'GOMEMLIMIT';
const LIMIT_SHARE = 0.75;
const MIB = 1024 ** 2;

function isSet(value: string | undefined): boolean {
  return value !== undefined && value !== '';
}

export function collectorSettings(
  environment: Environment,
  memory = machineMemory(),
): Readonly<Record<string, string>> {
  if (isSet(environment[COLLECTOR]) || isSet(environment[MEMORY_LIMIT])) {
    return {};
  }
  const megabytes = Math.floor((memory * LIMIT_SHARE) / MIB);
  return { [COLLECTOR]: 'off', [MEMORY_LIMIT]: `${String(megabytes)}MiB` };
}
