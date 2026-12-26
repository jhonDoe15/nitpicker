import { spawnSyncWithOutputFile } from '../../../../../../core/tooling/output-file/output-file.mts';
import { fieldOf, textOf } from '../../../../../../shared/values/readers.mts';
import type { SpawnCall, SpawnResult } from '../../typed/process-types.mts';

export function sendableResult({ command, args, options }: SpawnCall): SpawnResult {
  const { status, stdout, stderr, error } = spawnSyncWithOutputFile(command, args, {
    ...options,
    encoding: 'utf8',
  });
  const result = { status, stdout, stderr };
  return error === undefined
    ? result
    : { ...result, error: { message: error.message, code: textOf(fieldOf(error, 'code')) } };
}
