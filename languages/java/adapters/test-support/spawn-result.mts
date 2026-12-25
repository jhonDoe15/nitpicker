import type { SpawnResult } from '../typed/java-values.mts';
import { parseJson } from '../../../../shared/values/readers.mts';

function missing() {
  const none = parseJson('null');
  if (none !== null) {
    throw new TypeError('Expected null');
  }
  return none;
}

export function spawnResult(fields: {
  readonly status?: number;
  readonly stdout?: string;
  readonly stderr?: string;
  readonly error?: Error;
}): SpawnResult {
  const { status = missing(), stdout = '', stderr = '', error } = fields;
  return {
    status,
    stdout,
    stderr,
    ...(error === undefined ? {} : { error }),
  };
}
